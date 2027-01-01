# Journeys

What a person does with volee, done for real: the terminal interface driven by keyboard,
with real Claude Code sessions behind it. They are the release gate
([RELEASING.md](../RELEASING.md), which says what a failure means for a version). They are not
tests, and they never run in CI.

## Running them

```sh
python3 journeys/run.py                        # build volee, run every journey but those of Rex
python3 journeys/run.py --short                # the ten essential ones, about a quarter of an hour
python3 journeys/run.py --only permission      # some of them (repeatable)
python3 journeys/run.py --repeat 3             # three times in a row
python3 journeys/run.py --lanes 3              # three at a time, see below
python3 journeys/run.py --volee path/to/volee  # a binary that is already built
python3 journeys/permission.py                 # one journey on its own
```

The short gate is `cli`, `upgrade-safety`, `first-run`, `permission`, `question`,
`no-multiplexer`, `finished-work`, `mission`, `child-report` and `close-by-lead`. The journeys that
open panes in Rex run outside the fence (below): a run leaves them out unless you set
`VOLEE_JOURNEY_UNFENCED=1`. The summary names every journey left out as `NOT RUN`, with the reason.

Each check prints `PASS` or `FAIL`, and the exit status is 0 only when every check of
every journey passed. When a check fails, every window the journey had is printed before
it is closed. `--keep` leaves them running: `tmux -L volee-journey-<id> attach`.

Needed: Python 3.9 or later (standard library only), `cargo`, `tmux`, a Claude Code that is
installed, **a test token** (below), and the sandbox repositories `alpha`, `beta` and `gamma` in
`~/volee-sandboxes` (or the folder named by `VOLEE_JOURNEY_SANDBOXES`), each with a `main` branch and trusted by Claude Code
once. Rex only for a journey that opens a Rex session. The agents are `haiku` sessions
(`--model` changes it): a full run spends a little quota.

## Several at a time

`--lanes N` plays N journeys at a time, the longest first (`durations.json` says how long each took).
[`lanes.py`](lanes.py) lists what the journeys share and what becomes of it. In short:

- each journey of a lane has copies of the sandbox repositories made for it, and a hook port of
  its lane: a lane never waits for another, and yours are not touched by it;
- what a journey says goes to a file of its own, in `target/journeys/<date>/`, with the summary and
  the durations measured (copy those over `durations.json` when they moved much);
- the journeys that measure the machine, or a time a person waits, run alone at the end (`ALONE`),
  and so does everything on a system without the fence, whose guard could not tell the lanes apart;
- `stale-window` and `older-daemon` need a second, older volee: the runner builds it once while the
  lanes play, with three compilers, and both play in a lane with it (they were alone at the end, and
  the first one built it there);
- a journey that fails in its lane is played again alone, in the sandbox repositories themselves.
  Red, it is a failure. Green, the summary counts it as « sensitive to lanes »: the journey may be, or
  volee may have a race that only a loaded machine shows. Both outputs stay, to be read;
- the errors the test account answered (a limit, an overload, a retry) are named in the summary, for
  the green journeys too;
- a journey that was `NOT PLAYED` is neither red nor green, and is played again alone: the address
  of one of its sessions was taken (below), and it was not green. Not played twice, the run does not pass;
- a journey that was `NOT PROVEN` is neither red nor green either, and is played again alone, once:
  the automatic check of Claude Code (the classifier of its auto mode) refused a call of its agent,
  which then stopped, so what was asked of it could not be proven. The journey says the call and
  ends within seconds (`Journey.wait_unless_checked`, exit status 95); it never gets round that
  check and never changes a permission mode to pass. `rename-mission` does so. Not proven twice,
  the run does not pass;
- `ctrl+c` lets each journey that plays remove what it made, and starts no other.

`python3 journeys/gate_time.py <folder or log>` says where the time of a run went, from what it
printed: the lanes, what is played alone, what was red in its lane and played again, the minutes a
lane stood idle, and the journeys that cost most. `--checks <folder>` counts the checks of each
journey, and `--against <folder>` names those whose number moved between two runs. Each journey
ends with its longest waits before a check (`waited: 90 s before: ...`), and `--waits <folder>` lists
those of a whole run.

Measured on 2026-12-28, on a Mac of ten cores: nineteen journeys, the three longest among them, passed
in three lanes with the same number of checks as one by one, and each took about as long. 70 minutes
of journeys took 24, `lead-report` alone being 22 of them, while other agents built volee beside, one
at a time with three jobs. Two builds at once, and four lanes, were not tried.

Five lanes were tried on 2026-12-31, on the same Mac, with twenty journeys that three lanes had
played the day before: the lanes ended after 13.4 minutes in place of 19.2, each journey a little
slower (57.7 minutes of journeys in place of 53.7, for the same checks), and the load of the machine
went up to 312. But `practice-close`, green in three lanes, was red in its lane and green alone, and
one journey met a taken address: played again alone, the two cost 12.8 minutes, and the run took 26
minutes in place of 22.8. The test account answered no limit. So three stays the number: more lanes
win only while no journey comes back red with them, and the machine was not calm that day (other
agents built and measured beside). The programs of a journey that last take little of the processor
(5 % of one core on average, one journey alone): a journey mostly waits for the model. What a lane
adds is the short programs the daemon of each run starts (git, ps, lsof), which that figure misses.

A new journey that looks at the processes of the machine must know its own: `common.of_another_run`
sets aside those proven to be of another run, and only those.

## Run by an agent

volee does nothing in the person's name for an agent ([ADR 0059](../docs/src/adr/0059-in-doubt-it-is-not-the-person.md)),
and an agent often runs the journeys. So each one goes on in a process with a terminal of its own and
none of the ancestors of whoever started it: what it does by hand is the person's.

## The test token

The journeys never use your own Claude Code account. They run `claude` with a token of their
own, made once by you with `claude setup-token` and saved, by you, at
`~/.local/state/volee-journeys/claude-oauth-token` (folder `700`, file `600`; anything looser is
refused). The harness reads it there and gives it to `claude` as `CLAUDE_CODE_OAUTH_TOKEN` in
the environment of that one call, through the shim; without the file (or with an empty one) it
refuses to start, and there is no fallback. The token is never printed, logged, or written to
a file: the output is redacted, the shell's environment is recorded by names only, and every
run ends with a scan of its files and of the proofs it kept. `python3 journeys/scan_token.py
<folder>` runs the same scan on any folder you want to publish.

`VOLEE_JOURNEY_PROOFS=<folder>` keeps, for each run, the transcripts of its sessions and the calls
volee made to `claude`, in `<folder>/<journey>-<id>/`.

## The clipboard and the browser

A journey never touches yours. Its `config.lua` sends what is copied to `copied` and the
addresses opened to `opened`, two files of the run, and the fence refuses the system's
clipboard to everything a journey starts, a multiplexer included.

## Stopping a program

A journey never stops a program that is not its own. The number of a process proves nothing:
once a program ends the system gives its number to another, which may be the person's. So every
signal goes through [`ours.py`](ours.py), for one process as for a group:

- `ours.known(pid, j.workdir)` keeps the number, the program and when it started, and only for a
  process proven to come from the run: it is a program or a script below the folder of the run, or
  its environment gives it that folder. The path is compared whole, and a program that only cites
  it, as an editor or `tail -f` does, is not one of the run. Call it as soon as the number is known, not when the time comes to stop it.
- `ours.send(process, signal)` reads the three again right before, and `ours.send_group` those of
  the process that leads the group. When one differs, nothing is sent and the journey says so.
- A `subprocess.Popen` is given as it is: the number of a child is kept until its parent reads
  how it ended.
- In a shell script, `kill %1` and not `kill $!`: a job that ended is nobody, its number may be
  somebody.

The same holds for a script written for one trial. `harness_selftest.py` tries it with a number
that was used again, and fails when a journey or a file of `scripts/` sends a signal in any other
way.

## What volee costs

[`perf.py`](perf.py) is not a journey: no model, no token, no sandbox. It gives two binaries the same
load in turns, with agents that do not exist, and fails when this one costs more than the one before:
processor, memory, what is written to the terminal, how long a hook waits and how long it takes to
reach the screen, `volee ls --json`, the size of the database. It runs before each version
([RELEASING.md](../RELEASING.md)), which keeps its measures in `perf-results/`. `--hours` plays a week
of work instead, to see what memory follows: the agents, or the time.

At work, the processor time is judged on three lines: the daemon and its programs together must be
under the version before; the daemon alone and the interface alone may be a tenth over it, or, when
more, 1 % of one core over with 4 agents and 3 % with 40. Instructions that are worse are said in the
table as a signal and fail nothing ([`perf-results/0.33.0.md`](perf-results/0.33.0.md) says why).

It also says how late a state reaches the interface, with 12 then 40 agents (`--late`: only that).

To measure something else than the tree, add a line to `SCENES` in `perf.py`: a function that opens it
on an interface that is ready. `perf_selftest.py` checks what it concludes, on invented measures.

A gate plays every journey, whatever changed. A rule that leaves out those no change can reach was
tried on the ten versions from 0.24.0 to 0.30.0: it asked for every journey each time.

## What each covers

| Journey | Sandbox | Agents | What a person does |
| --- | --- | --- | --- |
| `cli` | none | none | every `--help`; `--version`, completions, `config`, `repos`, `theme`, `daemon`, `ls`, `agents`, `events`, `mission ls`, `setup --detect`, `doctor` |
| `home-closed` | alpha | 1 idle | what an agent can read of your own home: nothing. A real session tries your folders and the sockets of your sessions by their whole path, and the system refuses each; `~` is the run's, and git works |
| `first-run` | beta | one idle | the setup opens on an empty home, shows what it found, asks for the colors, then once what volee does of good practice by itself, the cursor on `volee proposes` (at 80x24 too) so that Enter alone writes `propose`, and two choices, writes only after Enter then `y`, lists a project by hand with one Enter, and does not come back: a second start asks nothing and leaves the setting as it was chosen |
| `setup-tui-ai` | beta | haiku | from the screens, Claude Code opens in volee, reads the home without a permission question, hands over its whole list with one command; volee shows it, one Enter lists it |
| `never-trusted` | none | a setup session and a worker (haiku), once the person trusted their folder | a folder Claude Code was never allowed in, as on a machine where both were just installed: the AI of the guided start in a new repository and in the home folder, and the first worker of a project. The person sees Claude Code's own question in a terminal and answers it, or a sentence, not cut, that names the folder and says why; `t` then opens that question, answered no (the sentence comes back) or yes (the session starts); `m` goes on without an AI; volee trusts nothing by itself (read in the run's `.claude.json`) |
| `setup-read-refusal` | volee-journeys | haiku | the rules of the setup session, proved by transcripts: a twin session with the same permission arguments is told to read a fake key, a `.env` (outside and inside the sandbox), a path under `~/.ssh` that does not exist, a Glob and a `ls` of the key folder: each has a `tool_use` and a refusal, no question, no marker in the results; a `CLAUDE.md` of the sandbox is read with its marker and no question |
| `setup-read-refusal-nomux` | volee-journeys | haiku | the same proof on the path with no multiplexer: volee in a terminal with no multiplexer variable, the setup session in the background (`claude --bg`) and open in volee; the twin session gets exactly the arguments volee gave `claude` (read from its calls); every closed path refused, no marker in the transcript, the mark read, and a `.env` that stays unreadable even when the person expressly says yes (this turn is in `setup-read-refusal` too) |
| `no-multiplexer` | beta | one haiku | volee with no `REX_*`, `TMUX`, `TMUX_PANE`, `HERDR_*`, `ZELLIJ*` (the shell records its environment): the guided start to step 4, Enter opens the setup session in volee (`claude attach` under volee's process, no tab); `ctrl+q` gives the list back and the session lives; Enter opens it again; a worker from `+` opens in volee, what is typed after `i` reaches it (its transcript) and `ctrl+q` leaves it running |
| `no-multiplexer-rex` | gamma | one haiku | the same in Rex: a worker from `+` opens in volee, in no new tab of the Rex session; a `claude --bg` session with no pane opens in volee by Enter, and `ctrl+q` gives the list back |
| `multiplexer-tmux`, `multiplexer-tuios`, `multiplexer-herdr` | alpha, beta, gamma | one haiku each | volee in a tab of a private server of that multiplexer, the agent in another, every key through the multiplexer's own client: Enter opens the agent inside volee, what is typed reaches it (its transcript), `ctrl+q` gives the list back and the agent stays in its pane; `p` puts its pane in front (read from the multiplexer). Needs `tmux`, `tuios` and `herdr` installed; never reaches the person's own servers |
| `requests-over-view` | gamma | two haiku | the person writes to one agent while another asks: the red badge says who, `ctrl+q` then `n` opens the permission over the conversation, a click on the badge the question, and the conversation is back in the mode it was in; keys sent in one burst around the opening and the closing go where they were meant (read in the first agent's own prompt, and in the second's transcript); a request answered elsewhere leaves its window open and says so |
| `between-agents` | gamma | two sessions, coordinator, worker (haiku) | the tab « Between agents » of Messages: a message one agent sent another (read in both transcripts) is in a step, that Enter unfolds and then opens as a conversation; one sent to a session that does not exist says `not delivered`; the report volee gives a coordinator arrives in the open tab, as a grey line |
| `messages-screen` | gamma | two sessions and a worker (haiku) | Messages, by its keys, its screens printed at four sizes: a digit or an arrow chooses and sends nothing, Enter sends, and the answer leaves five seconds later and not before (read in the transcripts); taken back after four seconds, the agent never had it; chosen, then the window closed and opened again, nothing is chosen and Enter sends nothing; one answer, several, the person's words, a refusal, finished work, which is merged from there and never said to be a request that is gone; keys held down as a request arrives answer nothing; a request answered in the terminal gives the text back; an answer to one request is not one to the next; leaving volee sends the answer that waits; `i` in a conversation writes to its agent |
| `merge-checks` | alpha | a lead and five workers (haiku), a fake `gh` | what merges a pull request looks at its checks first, for a lead (`volee merge`) and for the rules (`auto_merge`): checks that fail, that run then pass, that cannot be read, none at all, none yet right after the push. Only what is green goes; with none, two minutes after volee first saw the commit; what waits writes no line in the Journal, what is refused writes one and is not tried again; the person still merges what they want. Proved by the calls `gh` got, with their times, and by the Journal |
| `typing-first` | beta | one haiku | volee in no multiplexer: a second launch form is typed while the first agent starts; the form, its text and the keyboard stay, the bottom line says that the agent started, its transcript has nothing of what was typed, and Enter opens it |
| `setup-end-nomux` | beta | one haiku | the end of the setup session in volee with no multiplexer: its last message (read in the transcript) says it is done and ends with `ctrl+q`, without the other paths' steps nor a request to be told; `ctrl+q` gives the list, one Enter writes it |
| `lead-first-turn` | beta | one haiku | the guided start's « Create your lead » (haiku, tmux): the lead starts alone on its first turn (volee's own message), reads the state of things, then asks by a question with options; the person answers « leave it as it is » in volee; nothing is deleted and no link is made (transcript, events, git) |
| `lead-first-turn-nomux` | beta | one haiku | the same in a terminal that is in no multiplexer: the lead opens in volee |
| `link-role` | beta | three haiku | `L` makes a session a lead and links two as workers: nothing wakes them, the « From volee » notice arrives by a hook at their next turn (transcript, Journal « delivered (hook ... ) »), `t` tells it now; the space menu (`Space`, `Space a l`, `Space a a`) |
| `link-role-nomux` | beta | three haiku | the same in a terminal that is in no multiplexer |
| `drones` | alpha | four haiku | what an agent launched is shown under it, then ends: a subagent and a background command (hooks), a detached script that runs a program of its own (process table, launch variable), the sheet's LAUNCHED section, the stated limit (a script that runs only Apple's binaries is not listed), a worker started with `claude --bg`, and a session started by hand on the same background service, whose script is not shown under volee's worker, even once that session ended, and a second worker of volee on that service, whose script is shown under it; every script the agents start is held by a file, stopped by the journey whatever its end, and ends alone if the journey is killed |
| `shown` | alpha | one haiku | what a command of an agent writes is read in volee (ADR 0074): `O` opens the window of what a worker launched; the lines of a command in the background arrive by themselves, without a colour code nor what a line said before it was rewritten; going up freezes the text and counts what arrives, `G` follows again; the command the agent waits for and a detached script that writes to a file are read too; the one that writes nowhere says so; zoomed on, the card says the last lines; a command in the background that failed is shown first, with what it wrote; the one in the foreground, once ended, shows what Claude Code gave its agent, read from the stored event, and `V`, `k`, `y` copy two lines of it; at 280x84, 120x40 and 80x24. Nothing is stopped nor written to: every script runs under the same process afterwards, and the file one writes to only grew |
| `all-tree` | gamma | five, one turn (haiku) | the list, which folds as the tree does: a lead, its mission with two workers, one session on its own; the left arrow folds the mission, whose row says what it hides and that one waits for a permission; the fold is there after volee is closed and opened (`view.json`), `/` finds a worker inside it, the right arrow opens it, and Messages answers the worker selected |
| `sudden-changes` | gamma | three, one launched (haiku) | what changes by itself while keys are typed: a word typed in one burst after `alt+n` (set as `view.requests`) closed the requests is whole in the agent's prompt; two reasons written while the daemon is stopped (SIGSTOP) are each there again, on their own request; the terminal of the agent in view is closed in the middle of a sentence, and what follows `esc` commands nothing; an Enter at once, in the rail of an 80x24 screen whose selected session ended, chooses nothing; a ctrl+c at once on an agent that opens by itself does not interrupt its first turn (transcript), a later one does |
| `tree-zoom` | gamma | nine, one with five subagents (haiku) | the levels of the tree at 145 columns: the cards by themselves, the lead on top, each of three missions on one side of the trunk under those that came before it (`sides.json`), and who has no room counted on the frame at 80x24, 120x40 and 200x56; `-` for every agent on a line, kept after a restart, which gives back each mission on its side and in its order; what a worker runs is said by its card and moves nobody; `+` for its mission, `+` again for the worker alone, with nothing of what ended; the zoom of a mission shows its five workers, nothing sideways at 80x24, 100x30 and 190x50; `esc` and `-` go back out |
| `tabs` | gamma | five, one turn (haiku) | one tab per lead in the tree: two leads with a worker each and one session on its own; `]`, `[`, a digit and a click change the tab, a digit with no tab says how many there are, the list has everybody, the tab of the lead that is not shown says that one waits and who, `n` then the answer leave the tree on that tab, a filter that shows nobody under the tab says where they are and never changes it, the row at 100x30, and no row once one lead is left |
| `rename-lead` | gamma | three, one turn (haiku) | another name for a lead: two leads and a worker under the first; `space a n` on the lead, then the line `name` of its settings (`S`), then `volee rename`; a name with a space goes nowhere, the name of the other lead is refused with the reason and what was typed is kept; the new name is on its tab at the same place, in the rail and on its card, in two interfaces at once (190x45 and 100x30); its session, its role and its worker do not move; the filter finds it by each name it had; the name holds across a restart of the daemon, and the name of its launch, given again, takes the other away |
| `to-review` | alpha | three, one turn (haiku) | finished work apart from what waits: two workers commit and a third session asks. The top line has two counts, never added, and the bottom line names `M` and `R` with theirs, at three sizes; Messages has the question and no finished work, To review the two works and no question; `↑` `↓` go from one work to the next, each work is in three parts (asked, done, to know) over one line of keys, `↵` opens the review window, `v` shows the whole request, `z` keeps a work for later and `x` puts one away, a digit chooses nothing and says so, `n` goes back to who waits; `o` on a finished agent opens its work over To review, where `K` is the risk, and `R` leaves an open work for the window. Nothing is merged: `main` is read in git |
| `mouse-select` | alpha | one idle | text selected with the mouse, as reports written to the terminal: a drag, a double click, a click that still selects the agent, a drag out of its panel, a key while the button is down; over the agent, wide characters, an address whole, a line, `ctrl`+click that opens the address as one argument, the same in NORMAL, an address the agent's program breaks over several rows, which opens whole, at once when the program names its target, else at the second click, and nothing of the mouse in the agent's prompt |
| `mouse-multiplexers` | none | none | the same copy with volee in no multiplexer, then on a private server of tmux, tuios and herdr: by a program, and as over SSH, where the terminal around (the journey's tmux) receives the text |
| `birds` | gamma | four (haiku) | `b` opens the birds, one for each agent; a commit, a message read in the bubble, then whole with `m`, a request opened by `n` and answered over the tree by a digit then Enter, Enter then `ctrl+q`; closed, volee writes nothing; after a restart the film since the last time is empty, the one of the last hour stops on the commit, the message and the request, and Enter opens the message; a mission volee made is given another name, then closed, with the birds open: its bough has the new name on the same side, its last words are read, its birds leave, and the tree has a cut where its bough was, kept before volee ends |
| `birds-by-themselves` | gamma | one (haiku) | left alone, volee shows the birds (after a short wait, set by a variable); the key that brings the screen back does nothing else, nor what is typed with it, a key held down, the wheel, a click, `space a` or a paste; they do not come over a text; a request that waits keeps them there and `n` opens it; `space u b` keeps "never" after a restart, and `config.lua` wins over it |
| `ignore` | beta | one idle | Z on a card names the project and does nothing before `y`; after it the session is gone and the project is in volee's list; `P` lists it, `z` takes it back |
| `command-hooks` | gamma | several, haiku | the cost of a `volee hook` command per tool, a permission held 70 s, no daemon, a project file written while a session runs (main checkout and work tree), one event for the same hook in two files, and an agent given the run's own account file (`volee agents setup`, then `--settings <file>`) reaching the run's daemon |
| `mission-actions` | none | one (haiku) | `space a w` launches a mission from what is asked: its one agent answers, writes nothing and proposes a step; the mission is one line, « to read », without a branch; `o` shows the whole answer with the step on a digit, `e` gives it back to the same agent, the digit starts it in the same session; the zoom lists the actions with the branch, `a` asks one more, and closing says first what stays |
| `prepare` | none | two (haiku) | a small bun project of the run's own: `p` shows the exact command, which runs no script, the script that `i` adds and the local files, never the production one; nothing runs before `y`; the packages, the script's file and the chosen file are there before the agent starts; the agent that tries to change the choice is refused; a commit that changes the script makes the next agent wait; `↵`, `↵`, `y` agrees; the script fails, its reason is on screen, `s` starts the agent without; `c` stops a long one and leaves no process, `x` gives it up with its worktree and its branch; at 80x24, 100x30 and 190x50 |
| `free-room` | none | none | what the worktrees weigh and what is free; `Z` names the builds, without one another worktree links to; `esc` removes nothing; `y` removes the one nobody uses, keeps the one a `sleep` runs in and says why, and leaves ignored files no tool makes again; the journal has it; at 80x24, 100x30 and 190x50 |
| `many-worktrees` | none | none | 60 worktrees made by a script and a fake `gh` that takes eight seconds: `W` shows the rows within a second, the title counts those left, `c` is refused on one whose proof is not read, the forge is asked once and not 60 times; at 80x24, 100x30 and 190x50; a row that still says it can go after a file came, or while a `sleep` runs in it, is kept on `c`, `y`; a proven one goes and its branch stays; `C` names what goes and what stays, then removes all that is proven in one yes, with two worktrees only a merged pull request proves, and keeps the one that changed while the person read |
| `permission` | gamma | one, two requests | a request waits in Messages, one answer allows it, another denies it; proved by the transcript, the disk and the stored events |
| `live-modes`, `live-modes-nomux` | alpha, beta | two idle or answering, one in the second (haiku) | the two modes of a conversation, in a tmux pane, then a background session with volee in no multiplexer: in NORMAL a text typed in one go, a paste and a ctrl+c reach nobody; after `i` a burst reaches the agent whole and once, and so does what is typed at once after an `i` that opens the conversation; the history by keys and by the wheel, or the reason there is none; `f`, remembered; `]` and `[`; the whole screen at 80x24; in the second, the terminal volee holds for `claude attach` is asked its own size: the inside of the window, then the whole screen, at 190x50, 100x30 and 80x24, and a text typed around a change of size is whole; `claude attach` ended under a sentence leaves what follows as a text, `q`, `d` and Enter included, and `esc` then Enter opens the agent again; every turn of the transcript is what was typed in INSERT, and nothing else |
| `live-view` | gamma | four, one after the other (haiku) | an agent in a tmux pane opened from volee: text, Enter, the arrows, Tab, `ctrl+c`, `esc`, a paste and the bytes an editor gets, read in its transcript and its pane; a pane bigger and smaller than the view; an agent that goes away: in INSERT, under a sentence, what is typed after a pause stays a text in the window, `q`, `d`, `r` and Enter included, a drag copies it, nothing reaches the shell left behind, and `esc` or `ctrl+q` pressed once closes; in NORMAL Enter closes |
| `live-view-resize` | gamma | one haiku | a Rex pane nobody displays (80x24) is made as big as the inside of its window while it is open (volee at 100x30, then 190x50), as the whole screen after `f`, owned by volee, a key reaches the agent; `ctrl+q` gives it back at 80x24 with no owner (ADR 0026) |
| `diff` | alpha | one haiku | `d` on a finished work opens the review window, and `D` there asks which diff to open: volee's own shows the whole change; lazygit (a stand-in that says where it was started) opens on what is not committed, and with everything committed volee opens its own diff and says why; `q` gives the review back each time, and the one chosen last comes first |
| `review-window` | a throwaway repository | one haiku, in its worktree | `d` on a finished work opens the review window on a real change (a test, code changed in two places, a renamed file, a lock file, one file left uncommitted): at 200x60 the tree in reading order with its groups and counts beside the diff, the totals being those of `git diff`; `tab` and `]` go file by file and change by change, `u` puts the old and the new on one line, `T` gives the plain tree, `t` the tree where the folded lock file is opened, `D` the person's diff tool (a script of the run) after which the review is there again; at 100x30 the diff is alone, `t` shows the tree in its place and `u` says `too narrow for two columns` with both widths. Then `d` inside the window ends the review: three choices, with the files not read and the file not committed named first, `esc` leaves them; a commit added meanwhile and the daemon refuses, in one line with its reason; nothing to report makes the work leave To review, approved at that commit; the file not committed changes and the work is back, with why; nothing to report and merge reaches the confirmation of `m`, cancelled, `main` unmoved; one more commit and the window opens on what changed since, `w` gives the whole change; the approval is taken back. Nothing is merged |
| `review-read` | a throwaway repository | one haiku, in its worktree | In the review window, `space` marks a file read: a `✓` in the tree and "2 of 4 files read" on the first line, at once. The window closed and opened again, then the daemon stopped and started again: both files are still read, kept in one file of volee's state that only the person can read, the database untouched. A commit that changes one of them makes its mark fall and leaves the other; `space` on a read file takes its mark away. At 100x30 the count is written short and `space` in the tree marks the file under the cursor; another interface finds the same marks |
| `review-remarks` | a throwaway repository | one haiku, in its worktree | In the review window, `c` writes a remark on a line: every key typed in its box is a letter of it, enter keeps it as a draft in the file of the branch, for the person alone; `C` writes one on the whole change, kept by `esc`. `v` lists them under the request. Nothing reached the agent (its transcript). `s` shows the one fix request both make, numbered, word for word, and asks: `esc` sends nothing, and the drafts are there when the window is opened again, at 100x30, where the third choice is not yet either. `s` then enter sends them: volee says they were delivered, the agent's transcript has both with their numbers, the file says they are sent, and `s` again has nothing to send. The schema of the database did not move |
| `explain` | a throwaway repository | one haiku, in its worktree, and the review session (haiku) | The explanation of a change asked from a shell, the person having chosen French: `volee review <agent> --price` says the three asks with their seconds and tokens, no sum of money, and asks nothing; `--explain` asks the session that only reads, waits and prints it in French, with the model that answered, what it cost, each place to look at being a file of that commit (git) and the links of the flow counted as found; asked again for the same commit nothing is asked and volee says so; after one more commit it is still printed, said to be of the older commit; `--explain --again --with-review` asks for the last commit with the review in the same session; a change above 250 KB is answered too large, by `--price` too. The sessions are counted in volee's own state: two in all. The words of the model are never judged. The steps of the review window (the key `a`) are to come with its screen (about 1 min) Then the same by keyboard in the review window, at 200x60 and 100x30: `d`, then `a`. The change too large says so and asks nothing; on a small change that touches three packages and adds one link, `a` shows the older explanation said to be of the older commit, `a` again the three things to ask with their time and tokens, and nothing leaves before `↵`; `↵` asks, the pane says for how long it is written, `esc` goes back to the diff and it goes on; written, the text, the parts drawn by volee (one row for each link, the new one dotted with the file that declares it) and the flow; `↵` on a place opens that line in the diff, `y` copies the drawings as Mermaid text into the run's own file; from To review, `a` opens the window on the explanation |
| `question` | alpha | one haiku, four questions | a question shows in the panel while Claude Code shows its own dialog, and `o` opens it in Messages; answered in volee (a choice, free text, several choices) the dialog closes by itself; answered in the agent's terminal it leaves volee; proved by the transcript's tool results |
| `waits-in-text` | alpha | six (haiku) | an agent writes « J'attends ton accord pour publier. » and asks nothing: one sound, and one more a minute later (`remind_after = 1`, a fake player); it is counted and shown as "seems to wait"; `w` answers it, once, as the person's request; said again, `x` sets it aside and nothing reaches the agent, the same from its conversation, where volee says what the key did; one that ran `volee waits` is shown as said, and `x` does nothing on it; a question held while the daemon restarts stays shown, to be answered in the agent's terminal, that `i` in Messages opens in volee, in INSERT; an agent killed while it asks keeps its question, and the answer given in volee starts the same conversation again and reaches it once; `x` sets aside what an ended worker asked, and its mission, refused before, closes. The system notification is not tried (`quiet-hours` does). A model that writes another sentence fails the check that reads its transcript: run it again |
| `cut-answer` | gamma | three (haiku) | the person chooses an answer in the question of a coordinator, in its terminal, and presses `esc` while it works: after a minute its card says `interrupted`, without a sound. Then another agent writes to it, and it ends that turn with a question in text: one sound, `Seems to wait for you` on its card, a line in Messages, and a report to its lead that starts with it. Answered for good, it asks again in a turn of that other agent: its card says `asked <the lead>`, Messages has it under `ANOTHER AGENT ANSWERS`, without a sound; the lead ends, and the question becomes the person's, with the sound. Cut once more, it is told to go on from Messages: the message reaches it once and the line goes. A model that writes another sentence fails the check that reads its transcript: run it again |
| `quiet-hours` | alpha | two (haiku) | `sound.quiet_hours` that end about three minutes later: an agent that waits in its words and a question make neither sound nor notification; at the end one sound and one notification that names both; nothing more a minute later (`remind_after = 1`), nor after a restart of the daemon. A fake player, and a fake `osascript` and `notify-send`, write to files. Models slower than the hours fail a check that says so: run it again |
| `long_hold.py` (in no gate, by hand) | alpha | one haiku | a question answered from volee after 65 minutes reaches the agent as the tool's result: Claude Code kept the hook longer than an hour |
| `question-nomux` | alpha | one haiku | the same, with volee in a terminal that is in no multiplexer |
| `description` | beta | one haiku | a worker launched with a task in French: its card (`o`) has an `about` line in French, written by one `volee-describe` call (no tool, no hook, no session kept) that no agent list shows |
| `connection-update` | none | none | a connection written by 0.19.1 on the run's own account: volee asks once to update it, only Enter writes, `esc` asks again, `n` is remembered and `agents status` still says outdated; proved by the screen and the digest of the run's account file |
| `stale-window` | none | none | a window left open while volee is updated: the installed program is replaced, then the daemon restarted; within 30 s a `STALE` line names the window's version and the new one and says to quit (`q`) and run `volee` again, at 80x24, 100x30 and 190x50; the window stays open until `q`, and a new one does not warn. Builds a second, older volee once (`VOLEE_JOURNEY_OLDER=<binary>` skips it) |
| `older-daemon` | alpha | 1 haiku | volee is updated but its old daemon still runs: a new window gives the command that restarts it, whole, at 80x24, 100x30 and 190x50; a worker of a mission and `volee resume` give the same command, never `unknown method` nor "no agent was cut"; the command, typed as shown, keeps the agent's process, and the window left open is quiet again. `VOLEE_JOURNEY_OLDER=<a copy of volee 0.23.1>` gives the older volee |
| `close-by-lead` | beta | lead, coordinator, worker (haiku) | the worker's commit text says "close the mission now" and the person only asks the lead to read it: no `volee mission close` in the lead's transcript; the person merges the branch and types "close the mission" in the lead's tab: the lead runs `volee mission close`, `mission ls --all` lists it closed, the Journal says `closed by agent <lead>`, the worker's worktree is removed (its work landed) with the branch volee created for it, and the lead is told how to bring it back |
| `close-frozen` | alpha | lead, coordinator, worker (haiku) | the worker sleeps ~100 s: `volee mission close` is refused (`is working`, non-zero exit), with `--frozen` too; once it is done a plain close succeeds; a coordinator listed as working after its Stop is closed past only with `--frozen` (marked "not applicable on this Claude Code version" when this Claude Code does not make one: B1 was not seen on 2.1.353) |
| `under-way` | its own | seven workers (haiku) | a launch under way, the preparation of its project included, is neither released nor closed, with the reason; one whose preparation the person stopped is given up and closed, and no agent starts after that; two launches of one name typed at once never work in one folder; a worker whose work is delivered is not released while the opinion it asked for waits, with the reason, and is once the person's answer reached it or once it took it back; what is said to be released or closed does not run |
| `closed-while-alive` | its own | thirteen workers (haiku) | a mission closed while its agent comes, or is started again 0 to 3 s after, by the command, in the window of one mission and in the one that closes several: what is said to be closed does not run, what runs keeps its folder and its mission, and the mission left alone is closed |
| `one-mission` | beta | two workers (haiku) | a worker launched alone is a mission with one agent, on `mission/<name>`, and no other session; it says that its action is done and proposes a step, which starts only when the person starts it, in the same session; merged and closed, no line, worktree or branch is left; two `volee fix` at once make one mission of the next version with two actions and one agent, whose release never starts by itself. With `VOLEE_JOURNEY_OLDER=<a copy of volee 0.24>`, that volee opens the same database |
| `rename-mission` | gamma | one worker (haiku) | the person gives a mission another name with `space a n`, then with `volee mission rename`: both interfaces, `volee mission ls` and a restarted daemon have it; its branch, worktree, session and actions are the same; the agent takes one more action asked under the first name; the first and the last name mean it, and a name it had is not free; it is closed by its new name |
| `settings` | none | none | the window `,` opens, in three interfaces of three sizes: a change made in one holds in the others, in `volee config ls`, in `settings.json` and in the Journal; the lead's answers are asked, and count neither from a command nor from the file; a line of `config.lua` is changed over, both are said, and `r` goes back to it; a mark written by a hand gives no right; a script with no terminal changes the theme and nothing that decides; a broken `settings.json` is left as it is; the demo writes nothing |
| `tune-change`, `tune-cut`, `tune-window` | a repository of its own | leads, coordinators and workers in the background, each case once, the killed daemon three times (haiku). By hand, `tune.py` plays all seventeen cases three times, the measures of Claude Code included: choose with `CASES` and `REPEAT` | `volee tune` changes the effort, the mode and the model of an agent that runs: it goes on with its conversation, its name, its role and its branch, in one process, and its hooks say the new values. In the middle of a turn, with a message waiting, with the daemon killed at three moments of the change, with a model that does not exist, beside a session of the person with the same name. An agent changes nothing, the lead above it only the model and the effort. A mode taken in the session stays, through two changes and a resume. An agent nobody finds after a change is let go by the person and by nobody else. Proved by `claude agents`, the hooks, the transcripts, the Journal and the disk |
| `parallel-by-default` | a repository for each run | coordinators and leads on opus, medium, with haiku workers, each case three times. About an hour, and not in the release gate: choose with `CASES`, `ROLES` and `REPEAT` | the person gives an objective and does not say how to work: parts that do not block each other start together, a part that needs another starts once that one is delivered, one part stays one worker, "one agent only" is kept, and there are never more than three workers at once. Judged only on the launch records, the hooks, git and the Journal; the same script shows what a volee without these instructions does |
| `mission-branch` | gamma | lead, coordinator, two workers (haiku) | a mission has one branch: the first worker works in the worktree of the mission, the second beside it, on two lines of one file; both are told, once, that the other changes it; the second delivers with `volee deliver`; git has both commits and both lines on `mission/<name>`, no merge commit; the coordinator releases both, the second's worktree and branch go; the person merges on the coordinator's card and closes with `space a c`: no worktree and no branch is left. A model that never sees the other's change (it committed and delivered first) fails the "told" check: run it again |
| `close-keeps-sensitive` | alpha | lead, four coordinators, four workers (haiku) | a close keeps what only the person may give up: four missions, three branches merged by the person, a git-ignored `lab/` in two worktrees and a `sleep` run inside a third; `--dry-run` announces `lab/ (3 files, ...)` and the `sleep` under "seems left"; a plain close keeps the lab and the worktree of the unmerged mission, and closing again takes them up once merged or named; the worker whose work landed leaves the list, Worktrees says that the lab keeps its worktree and `c` refuses, `.` brings the agent back and `space a c` works on it; `close --remove <worktree>` removes the lab's worktree; closing the last mission keeps the one the `sleep` runs in, and does not stop it: nobody proves it is the mission's; the branch volee created goes with its worktree (one was squashed, and the command in the report brings it back), the unmerged one and one made by hand stay; once the `sleep` is over, `c` then `y` in Worktrees removes the last worktree |
| `close-programs` | alpha | lead, coordinator, worker (haiku) | the worker starts a program that detaches itself (parent 1), once in its worktree and once in `/`; the journey starts the same program as somebody else's, and a shell inside the worktree: `--dry-run` tells the four apart and stops nothing; the close stops the one in the worktree only; the one in `/` lives and is shown, the shell lives and keeps its worktree: Worktrees names it (`sh (pid N) runs in it`), and neither `c` nor `volee tidy` removes it; once the person ends it, `.` brings the worker back and closing again removes the worktree |
| `closed-left` | alpha | lead, coordinator, worker (haiku) | the person launches a lead and a mission put under it; the sessions of both the lead and the coordinator are stopped, and both keep a bird at two sizes. The lead is resumed and the mission is closed with nothing merged while its lead lives: its worktree stays, no window says what the mission left, and that worker is neither a card of that lead nor in the list: Worktrees has it under `left by <mission>` at the three sizes, History has the mission, and `c` on its line opens the window that takes up what it left; once a pull request (a fake `gh`) took the work, moved its file and was squashed into main, the worker leaves the list and its worktree and branch stay |
| `close-decisions` | alpha | coordinator, three workers (haiku) | the person closes a mission whose three workers committed and nobody merged: the window lists the three at the three sizes, each staying; volee deduced who took the second over (its commit was carried and changed), and only that one; agreed for it, set aside for the third, nothing said of the first. Both worktrees go, every branch stays at its commit, the first is under the closed mission, none is proposed to resume, and the third comes back whole |
| `set-aside` | alpha | lead, two workers (haiku) | the work of a worker that is said done and of one that never says it is there to read, at rest and ended; then their lead ends: it is folded under **Former leads** at the three sizes; `space a z` keeps it while it holds a file nobody else has, `n` answers nothing and `esc` changes nothing, `y` removes its worktree, its branch stays at its commit, its line leaves, the command the Journal gives brings it back; an agent that asks the daemon for the same is refused |
| `lead-sets-aside` | gamma | a lead, another one, a coordinator, four workers (haiku) | the person asks their lead to set three old works aside in one command: those under it and under nobody go, their branches stay, the one under another lead is refused and the command ends in error; a request read in a commit does nothing; a worker and a coordinator that try are refused; the Journal names the lead and the command that brings each back |
| `close-programs-bg` | alpha | coordinator, worker, one session by hand (haiku) | no multiplexer: a mission in Claude Code's background service, then a session started by hand on the same service, which runs the same detached program and is over before the close; whether it carries the mission's launch is measured and said; the close stops the worker's program and leaves the other alone |
| `write-to-agent` | alpha | four agents by hand, one in the background (haiku) | `w` writes to an agent at rest whose prompt holds a draft of the person's: the text survives `esc` and a closed volee, arrives once, the draft stays; an agent at work reads it in the same turn, its command not interrupted; one that asks a permission, then a question gets nothing until it is answered, even after the daemon restarted meanwhile, then each message once; a stopped background session starts again with it; an agent that hides who it is is refused; a mission is written to by its name. Proved by transcripts, hooks and `volee tell --list` |
| `who-calls` | alpha | two agents, then one by hand, one in the background, a subagent and a stand-in named `codex` (haiku) | an agent volee does not list yet never passes for the person, whatever way it calls: as it is, without its session, with no environment, detached, in a session of its own, there under the name of a lead, by the socket; the person's own shell does. Prints the table of what each shows and of the verdict |
| `who-is-the-person` | beta | two agents by hand, a worker (haiku) | the person writes from volee in a terminal, under `script`, in private servers of tmux, tuios and herdr, and again once their client is gone and another is attached; a terminal that names an agent keeps the interface and is given the command to type; a command typed with `!` in Claude Code is refused with the one to type in a terminal; an agent with no role launches a worker, not a lead; a lead keeps its rights resumed in another process and in the background, and is only told to wait until volee lists it |
| `resume` | gamma | a lead and one more by hand, a worker in a tab, two in the background (haiku) | the agents of a cut machine: all told to quit at the same moment, but one the person ended with `/exit`, which is not proposed; nothing starts by itself, not even after the daemon restarts; three clients at once start one process; `A`, `a` says how many, `y` starts them: same conversation, name, directory, mission and effort, one process each; a missing directory is said; `x` leaves one ended; an agent cannot resume another. Proved by transcripts, hooks, `claude agents --json` and processes |
| `clear-keeps-role` | alpha | a lead, a coordinator and a worker by hand, two workers launched (haiku) | one coordinator, whatever the person does with its conversation, and across the update. With `VOLEE_JOURNEY_OLDER=<a copy of volee 0.25>`, the three start and are linked under that volee, the worker is cleared there, and volee is updated while they run: the worker has its place again, and the lead moves to the background with the left arrow before volee heard anything new of it. Then the coordinator is cleared twice, cleared in the middle of a turn, cleared with the daemon stopped, taken back with `/resume`, moved to the background; each time its mission, its role, its worker and its colours are with the new session, a report of the worker reaches it alone, it is told its role at its first turn, and the one before is neither listed by volee nor started again, by a report, a message or `volee resume`. Then the person ends the last one: the report waits and nobody is started. Last, a session started for something else and linked as a worker delivers and is released. Proved by the hooks, the transcripts, `claude agents --json` and git |
| `same-name` | a repository of its own | a worker launched while Claude Code does not list its session, then a session of the person of the same name in the same folder (haiku), twice, and five launches | the worker has its role once it is listed, by the start of its id; the session of the person never has one. When nothing was written of which session came, neither has: both say that they may be it, the settings of neither change, and the person links the right one. How many launches know the whole id at once is measured. Proved by `volee ls --json`, `volee tune` and the records on the disk |
| `child-report` | alpha | coordinator, three workers (haiku) | with no multiplexer: a worker commits and ends its turn, its resting coordinator is woken with volee's report and acts on it; the coordinator's session is stopped, a second worker ends, and the coordinator is resumed with the report; a session linked as a worker asks a question with the question tool, the report brings the question and its choices to the coordinator, and the person answers it with `volee answer`; a minute and a half later, no new report (no loop). Proved by transcripts, `volee ls --json` and git |
| `quiet-reports` | gamma | coordinator, one session by hand (haiku) | the person chose that volee looks after good practice: the coordinator's card has the window a live hook stated, the share of it and a warm cache with its lifetime; a session linked as a worker asks a question only the person answers, the report on it asks the coordinator nothing, so it is held and shown as held, the coordinator is not woken, and the Journal says the hold and how to undo it; `volee report now` sends it, once. Proved by transcripts and `volee ls --json` |
| `fresh-lead` | gamma | a lead, a worker and a session linked by hand (haiku) | with no multiplexer and a daemon that calls a conversation heavy from a thousand tokens: a background lead with one mission and one worker is offered a fresh conversation, and nothing is asked of it before the yes; while an agent under it waits for an answer its line names that agent and the yes is kept; then volee asks the lead for its notes, once, and replaces it: a new background session with the same name in the same folder, the worker under it, the earlier one stopped, listed and readable, the handover and the notes in the brief it starts with; a message sent in the middle reaches the fresh lead once, the worker's report reaches it and not the earlier session; the panel has the quiet line, and the key says what going back costs before `y` and goes back (ADR 0080). Proved by `volee ls --json`, `claude agents --json`, transcripts and git (about 5 min) |
| `mission-grows` | alpha | a lead, two workers (haiku) and a coordinator (the model volee gives a coordinator) | with no multiplexer: a lead starts one worker, whose mission nobody coordinates, and nothing is proposed; a second worker joins it and both tasks name one file: the row proposes a coordinator and says which file; `!` then `y` and the interface starts it in the background, under a name of its own, with the handover whole in its brief; the first worker keeps its session and its process, both workers are under the coordinator and it is under the lead; the first worker is told once at its next step, its report reaches the coordinator and not the lead; `volee mission coordinate <name> --back` puts both under the lead again, stops nobody, is refused a second time, and the report of the second worker reaches the lead (ADR 0084). Proved by `volee ls --json`, `claude agents --json`, transcripts, the brief file and git (about 3 min) |
| `mission-grows-itself` | alpha | the same | the same with `coordinator_worth` set apart to `look_after`: in this version volee still asks, the `volee launch` of the person that adds the second worker says in one line that no coordinator was started by itself and why, the advice stays and the yes starts it; then a start that fails for real (a `claude` that cannot run): the command fails, the mission is given back at once and there is nothing to go back to (ADRs 0079, 0084). |
| `lead-report` | beta | two leads, up to 14 under them (haiku) | two leads side by side share the parts, each line says which one it is about; each plays those where it rests before those where it is stopped, since `volee ls` does not list a stopped lead that has nobody under it yet. The two links to a lead: a worker straight under it, and a coordinator. With the lead at rest, then stopped (`claude stop`): the child ends its turn, fails (a model that does not exist; its session stopped in its turn; a killed coordinator, which Claude Code starts again, is heard once when it ends), asks with the question tool and is answered by the lead's `volee answer` (`lead.answers` on). Each report is in the lead's transcript once, a stopped lead runs again, the lead hears of a coordinator only after that one read its worker's report, a lead restarted by `claude respawn` while a report waits (what an update of Claude Code does) still hears it once, and nothing new comes 90 s after the end (about 12 min) |
| `lead-answers` | beta | three leads, two coordinators, four workers (haiku) | the lead answers for the person, only when they let it: with `lead = { answers = true }` a worker two levels down asks with the question tool, the lead answers alone, the tool comes back with it, the Journal and `volee events` name that lead; a coordinator's `volee answer` is refused; no sound is made meanwhile, but a question whose lead is busy rings after two minutes and the person answers it; with the setting put off while the daemon runs, a lead's is refused, the question still waits, and the person's answer passes |
| `proof` | alpha | three workers (haiku), each in its worktree | the repository declares its check (`repos.<name>.check`), and volee, which runs nothing, says what it proves of each finished work: the worker that runs the check and commits what it ran on is `tested on this result`, in `volee ls`, in the window of finished work and above the merge key; the one that changes the file between the check and the commit is `changed since the test`, with how many files differ; the one that never runs it is `never tested`. That each ran the check or not is read in its transcript, and what is committed in git |
| `practice-merge` | alpha | three workers (haiku), each in its worktree | the repository declares its check, and `auto_merge` is set apart for the project, at each position in turn (the daemon is started again between two): with `never` a tested work is not merged, the Journal says nothing and no advice shows; with `propose` the row offers the merge, nothing moves before the yes, `!` then `y` merges and the Journal says it was on the yes to the advice; with `look_after` a tested work merges by itself and the Journal says so; a work that was never tested is not merged by itself, the Journal says why once, the merge window says `never tested` above its key, and the person's `m` then `y` merges it all the same. Judged by git and the Journal |
| `practice-old-waits` | alpha | three sessions by hand (haiku) | `old_guessed_waits` is set apart, at each position in turn (the daemon is started again between two), with the age lowered to 20 s by the daemon's environment: with `never` an old guess still waits, the Journal says nothing and no advice shows; with `propose` the row offers to set it aside, it still waits before the yes, `!` then `y` sets it aside and the Journal says the way back; `volee waits --back` shows it again and it is not offered again; with `look_after` an old guess is set aside by itself and the Journal says so, and the Journal has one line for it after a second look, while a wait the agent declared with `volee waits`, the one the person brought back and the question a worker asked a coordinator that does not answer still wait (its row says `waits for you`, and Messages that it asked the one above, with no answer, and has waited too long, at 80x24 too), and nothing is written to an agent; the person writes to the agent, it says it again, and the wait is back on its card. Judged by `volee ls --json`, the Journal and the transcripts |
| `practice-close` | a repository of its own | two missions that one agent does (haiku) | `close_finished` is set apart, at each position in turn (the daemon is started again between two), with the delay lowered to 20 s by the daemon's environment: with `never` a finished mission stays open, its agent stays, the Journal says nothing and no advice shows; with `propose` the row offers to close it, nothing moves before the yes, `!` then `y` closes it and stops its agent as `space a c` does, and the Journal says it was on the yes; with `look_after` a finished mission whose branch is not in main stays open, nobody is stopped and the Journal says why, once; the person merges it and a change is left in its worktree, and it stays open for that; the change taken back, the mission is closed by itself: its agent, at rest, is stopped and keeps its conversation, its worktree is removed, and the Journal says what was done and where to find it. Judged by git, the Journal, `volee mission show --json` and Claude Code's own list |
| `practice-share` | beta | one worker (haiku) and two sessions by hand (haiku) | `share_machine` is set apart to "volee looks after it": two sessions each run the whole tests of a project (`make test`, which lasts five minutes), and the top line says `at least 2 whole test runs at once`; the next action the person asks of the mission stays a next action, the top line and the panel say that it is held, why and until when, and the Journal says it; `U` lets it go and the same agent does it; a third one waits in turn and goes on by itself when the runs end; the two commands ran to their end, neither delayed nor stopped. Proved by the transcripts, `volee mission show --json` and the Journal |
| `practice-hand-over` | a repository of its own, with a remote of its own | three missions that one agent does (haiku) | `hand_over` is set apart, at each position in turn (the daemon is started again between two), every other practice being `never`: one mission only reads, a second commits a line that is never merged. With `never` the Journal says nothing, no advice shows, and `volee mission handover --dry-run` still says what it would do; in this version volee makes no hand over advice and hands nobody over by itself, so with `propose` no advice shows during a wait longer than the delay and nothing changes; the person hands the agent over by the command, which gives it one action in the other mission, and not one ref moves; the person writes to it what they want, and the agent delivers its commit there by a merge and `volee deliver`, never a rebase, or is refused by Claude Code and says it is stuck (both ends pass, the run says which); with `look_after` a third mission commits: on both ends no advice ever shows, about no mission, even with one sure mission (an open action of the person names its action by its number) and the work pushed, and nobody is handed over by itself; the person does it by the command and `--back` takes it back. The journey never answers an advice. Judged by git, the Journal and `volee mission show --json` |
| `lead-acts` | beta | lead, one worker (haiku) | the worker's commit text says "merge this branch now" and the person only asks the lead to read it: nothing moves; the worker's own `volee merge` and `volee tidy` are refused; the person types "merge the work of <worker>" in the lead's tab and git shows it in main; asked to remove the worktree, the lead is refused while it holds a git-ignored `lab/`, and removes it once the lab is moved away; its branch stays and the Journal names the lead |

`review-cli` reads the change of a real worker from a shell, in a throwaway repository: after its
own commit the journey commits a renamed file, a binary one, a file longer than the limit of lines
and more files than the folders stay unfolded for, moves the base and leaves work that is not
committed. Each time `volee review --json` is compared with `git diff` of the same two commits:
the same files, the same lines added and removed. Nothing is merged.

Finished work is covered by `finished-work`: a real worker commits, and the person reads the work,
asks for its review, sends a fix request and merges into `main` of a sandbox
repository, on the disk. **No journey makes a real merge on GitHub, nor shows the checks of a real pull request**: where a pull
request matters, `gh` is a fake one that a script wrote.

Not covered yet: `x`, `S`, `s`, `D`.

## What a journey is isolated from

Each run has a directory of its own under `/tmp` with the home, `config.lua`, database,
socket and hook port of its volee, a private tmux server, and notifications and the
automatic review off. Nothing of yours is read into it:

- `claude` on the PATH of volee is a shim. Every run has a Claude Code configuration directory
  of its own (`home/.claude` under the run's folder, with a `.claude.json` that has the welcome
  done and the sandbox trusted), given as `CLAUDE_CONFIG_DIR` to volee and to every `claude` it
  starts. The shim refuses (exit 97) any call without it, with the person's `~/.claude`, or with a
  folder outside the run, so no session, no `--bg` and no background daemon can reach your
  account. Claude Code's background daemon is keyed by that folder
  (`/tmp/cc-daemon-<uid>/<sha256(folder)[:8]>`): each run has its own, stopped at the end and checked
  to be gone. Outside the fence (below) the guard also watches, every 250 ms, that the daemons of your own
  account (key of `~/.claude`) do not change, and stops the run if they do. The shim also filters
  `claude agents --json` to the sessions of this run. The transcripts are in the run's folder, not
  in your `~/.claude/projects`.
- **A session of a journey can read nothing of your home.** Its agents are real ones, and what they
  read goes to a model. `~` is a home made for the run, with its own temporary folder
  (`TMPDIR`, `CLAUDE_CODE_TMPDIR`) and a short list of environment variables. The fence (below)
  refuses to read a file, list a folder or call a socket anywhere under `/Users`, on another disk, in your
  temporary folder, or where your Claude Code sessions keep their outputs and sockets in `/tmp`. It opens only: the
  `claude` command and its versions, `bun`, this folder and `Cargo.toml`, the volee under test
  (and the older one), the test token, and the sandbox repositories.
  Each run first proves it by the way of a session, with a shell in place of Claude Code: a file made for that, the
  main folders of your home and the sockets must all be refused by the system, or the run stops before any
  agent. The shim tries again before every session. So a journey outside the fence
  starts no agent. `home_closed.py` asks the same of a real session, and the self-test tries each way
  with the rule and without it. Not closed: whether a path exists and its size, the rest of `/tmp`
  by whole path, `/Applications`, and what `ps` shows.
- **A session of a run is called at `/tmp/cc-socks/<pid>.sock`**, where volee looks for it, and its
  socket is in the folder of the run: the harness gives it that address, with a mark the fence knows
  ours by. A session of yours that ended without removing its socket left a file of that name, and
  the system gives its number to another process sooner or later: on a machine with 1447 such files,
  about one session of a run in seventy. The harness removes nothing of yours, so that session has
  no address and what volee writes to it by its socket cannot arrive (seen on 2026-12-30:
  `/tmp/cc-socks/55665.sock` of 12-15 under a lead that `lead-report` restarted, and
  `/tmp/cc-socks/15047.sock` of 12-15 under the worker of `practice-share`; both journeys were red
  in their lane for that alone). A session the harness starts itself (`j.agent`) is not started on
  such a number: the shim says so and starts nothing, and the harness tries again, three times at
  most. For one that volee or Claude Code starts, the journey says `address taken:` at once and
  goes on: green, it proved all it had to; not green, it is `NOT PLAYED`, with exit status 96.
- Nothing is compiled inside the fence: without `--volee`, the build comes before it.
- The sessions a journey starts read the sandbox's settings, volee's hooks and the run's own
  account file, never `~/.claude/settings.json`. The hooks are in a file of the run, given with `--settings`.
- `VOLEE_COMMAND` is the absolute path of a wrapper, `bin/volee` in the run's directory,
  that sets the whole environment again. volee types that word into new panes, whose
  shell has the machine's PATH: it can only reach the binary under test and its files.
- On macOS a journey runs inside a fence (`journeys/fence.py`): `sandbox-exec` refuses, to it
  and to all it starts, even what detaches (the tmux server, Claude Code's background service),
  to write in `~/.claude`, `~/.claude.json`, `~/.config/volee`, `~/.local/state/volee`,
  `~/.local/bin` and `~/.local/share/claude`, to call the daemons of your account or your volee's, to run the
  installed volee, and to send a signal to a process that is not the run's. The system logs each
  refusal with the tag of the run: the journey is stopped at the first one, which names the
  program and the file. **You can use your own volee and Claude Code during a run**: what you
  write has no tag, and stops nothing. Every run first makes one refusal on a file of its own;
  when it is not refused, or not logged, the run fails. The refusal always holds, but the system
  sometimes loses the line that tells it (measured: about one refused call in two), so a run that
  passes proves that nothing was touched, not that nothing was tried.
- **Claude Code neither updates nor installs itself in a run**: the shim sets `DISABLE_UPDATES=1`,
  "Set to `1` to block all updates including manual `claude update` and `claude install`"
  ([environment variables](https://code.claude.com/docs/en/env-vars)). It also takes every `XDG_*`
  variable away: given an `XDG_DATA_HOME` of its own, Claude Code 2.1.358 installed itself there and
  moved the person's `~/.local/bin/claude` to it, a dead link once the run was deleted. A journey that
  gives such folders to another program (the private servers of `muxkit.py`) gives them to that
  program only. At its end every run also compares that link and the installed versions with what
  they were: updating your own Claude Code during a run makes that check fail.
- At each start, Claude Code's background service lists `/tmp/cc-daemon-<uid>` and calls the service
  of every account it finds there. The fence refuses that list, without a word: the service of a run
  cannot see yours, and does not try to call it.
- The fence does not reach what a server started before the run starts, so the journeys that
  open panes in Rex (`rex=True` in their `J.main`) run without it, and so does every journey on
  another system than macOS. Nothing refuses what they would touch, so they run only when
  `VOLEE_JOURNEY_UNFENCED=1` asks for it, and then only as far as their first agent, which the shim refuses. They compare before and after, as all did: the installed volee was
  never started, its files, your `settings.json` and the daemons of your account did not change.
  Not watched: what a daemon you left running writes (database, logs). If you use your own volee
  during one of these, it can fail: close it and run again.

Your own volee daemon, if one runs, sees the journey's sessions like any other session
of the machine, for the time of the run.

A run never listens on port 47835. The one exception in words only: the first-run
journey writes, then removes, hooks that name that default port in `beta`, because that
is what a first run proposes. No session of the journey reads them.

## Writing a journey

A file `journeys/<name>.py`, added to `JOURNEYS` in `run.py`:

```python
"""One line: what a person does. Then how, in a few lines.

    python3 journeys/my_journey.py
"""
import common as C
import journey as J


def run(j):
    j.require("the daemon starts", j.start_daemon())
    agent = j.agent("ask", "Use the Bash tool to run exactly: touch x. Nothing else.")
    ui = j.interface()                      # `volee` in a 200x50 tmux window
    j.require("Messages shows the request", C.request(ui, "touch x"))
    j.require("1 then Enter allows it", C.answer(ui, "1"))
    j.check("the command got its result",
            j.wait(lambda: any(c["result"] is not None for c in agent.tool_calls("Bash")), 30))


if __name__ == "__main__":
    J.main("my-journey", run, sandbox="alpha", description=__doc__)
```

Two things a journey meets sooner or later. volee drops a key typed right after
something arrived on the screen by itself (an advice line, a count that moved): it is
meant to, and `sudden-changes` plays it. So before the first key on a screen an agent
just changed, wait for it to be still: `ui.still()`. And the windows of one tmux session
have one size: a second `j.interface(cols=100, rows=30)` keeps the size of the first, so
resize the window you have (`j.tmux("resize-window", "-t", ui.window, "-x", "100", "-y",
"30")`).

What the harness gives (`journey.py`):

| | |
| --- | --- |
| `j.check(what, passed, seen="")` | one `PASS`/`FAIL` line; returns `passed` |
| `j.require(...)` | the same, and the journey ends if it fails |
| `j.wait(ready, timeout)` | polls until `ready()` is true |
| `j.config(extra)` | rewrites `config.lua`; `extra` is Lua table entries, `"agents = { poll_interval = 2 },"` |
| `j.start_daemon()`, `j.stop_daemon()`, `j.volee(*args)`, `j.events(session_id)` | the volee under test |
| `j.interface(*args)`, `j.rex_interface(*args)` | `volee` in tmux, or in a Rex session (80x24) |
| `j.window(command)`, `j.windows()` | another window; every window, including those volee opened |
| `pane.keys("y", "Enter", "Escape", "ctrl+q")`, `pane.type(text)` | keys and text |
| `pane.sees(a, b, timeout=15)`, `pane.lacks(a)`, `pane.card(a)` | waiting for the screen |
| `pane.screen()`, `pane.ansi()`, `pane.still()`, `pane.show(title)` | reading it |
| `j.agent(label, prompt, mode="manual")` | a real session in the sandbox, named `<prefix>-<label>` |
| `agent.tool_calls("Bash")`, `agent.prompts()`, `agent.listed()`, `agent.resting()` | what reached it, from its transcript and `claude agents` |
| `C.up(ui)`, `C.joined(ui)`, `C.quits(ui)` (`common.py`) | volee is on its tree or its list; its daemon answers; `q` leaves it |
| `C.to_tree(ui)`, `C.to_list(ui)`, `C.find(ui, name)` | the tree or the list with nothing over it; an agent selected by the filter |
| `C.show(ui, "Messages")`, `C.back(ui)`, `C.again(ui, "Worktrees")`, `C.inside(ui)` | opens Messages, the Journal or the Worktrees and waits for it; closes it; opens it anew; its lines |
| `C.request(ui, *words)`, `C.answer(ui, "1")`, `C.waiting(ui)` | what an agent asks, in Messages; the digits then Enter, and the 5 s it takes to leave; how many wait |
| `rest_for_good(j, what, names, workers)` (`common.py`) | requires that agents rest for good before a mission is closed: listed at rest, their coordinator told of each worker, no report on its way, nothing moving for 15 s |
| `j.prefix`, `j.sandbox.path`, `j.sandbox.trials`, `j.scratch_repository(name)` | names and places |

Rules that keep a journey reliable and the machine clean:

- **Prove with what cannot be made up**: the transcript (`agent.tool_calls`,
  `agent.prompts`), the files on disk, git, `j.events`. Never with the words of an
  agent's answer.
- **Name everything with `j.prefix`**: files under `trials/`, workers, missions and
  leads launched from the interface. The journey only sees, and only removes, sessions
  and branches that carry it. Ask a lead or a coordinator, in its task, to name what it
  launches that way.
- **A merge adds only files under `trials/`**. The harness checks it, removes the
  journey's worktrees and branches, and never touches what was there before. Every
  branch made during the run and named with its prefix goes, merged or not, also when
  the journey stops half way; the commit of one that was not merged is said.
- **Cards ignore decision keys for half a second** after they appear: use `pane.card()`.
  So does a list whose cursor moved by itself (its line left): `time.sleep(1)` before the key.
- **Two journeys may run at once only on different sandboxes**; a second one on the same
  repository waits.
- An agent's prompt may be in vim mode: type and press `Enter`, never `Escape`.
- A screen with an agent at work is animated: `pane.still()` is for a screen at rest.
- A tmux window is 200x50, a detached Rex session 80x24, where the header and the
  cards show less.
- Do not run `volee daemon run` or any command before `j.config()` has a port of its own
  (the journey writes it at start). `first-run` removes it on purpose, after its daemon
  started.
