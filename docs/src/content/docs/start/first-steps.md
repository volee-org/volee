---
title: First steps
description: Install volee, answer an agent, give it something to do, and merge its work.
---

## The whole way, in one film

![One work in volee, in seven steps. A sentence is typed in the window new mission, which shows the command it will run, and the agent starts. Its card says what it is doing. It asks to run npm test: Messages shows the command, and Allow, this time only is sent. Its work is finished: To review says what was asked, what the agent says it did and what volee checked. The change is read file by file, tests first. A remark is written on a line of page.js and sent as one fix request, read word for word before it leaves. The agent corrects, the work comes back with two commits, and it is merged into main: volee says the merge commit and its evidence.](../../../../public/films/story-en.webp)
*One work, from the sentence that asks for it to its merge, in volee 0.34.0. The agent is played from a script: no AI model ran. The band above the screen is not part of volee: it says the step and its keys.*

1. **Launch a work**: `space`, `a`, `w`, your sentence, `tab`, `→` to choose the project, `↵`. volee shows the
   command it will run, then runs it. Once you have a lead, you say the same sentence to it and it opens the
   mission: both give the same mission.
2. **The agent works**: `esc` leaves its conversation, which volee opens after a launch. Its card says what it
   is doing.
3. **It asks, you answer**: `M`, then `1` and `↵`.
4. **Its work is finished**: `esc`, then `R` opens To review.
5. **Read the change**: `d`, then `tab` from file to file.
6. **Write a remark on a line**: `j` to the line, `c`, your remark, `↵`, then `d`, `↵` and `↵` to send it.
7. **It corrects, you merge**: `esc`, `R`, then `m`, `m` and `y`.

The rest of this page goes through these steps one by one, on your machine.

## What you need

- Claude Code, already signed in.
- A project in git. **You have none?** Make one to practice on:

  ```sh
  git init -b main ~/practice && cd ~/practice
  echo "# Practice" > README.md
  git add README.md && git commit -m "First commit"
  ```

  If git asks who you are, run the two lines it shows, with your name and address, then the last line
  again.

You need no volee account, no key, and no tool such as tmux.

## Install volee

[One command](installation.md) does it. Then open a new terminal, and check:

```sh
volee --version
```

**You will see** `volee` and a number.

## Look around first

```sh
volee demo
```

This is the real interface, on invented agents. Answer them, open them, merge their work:
none of it exists. The demo starts no agent and costs nothing.

One limit of this demo: it shows the same invented change for every finished work. So the list says
`+15 −12` for `docs-fix`, and its review shows a larger change, asked in other words. With your own
agents, each work shows its own change.

Lead, coordinator, worker: each one is an agent, the same Claude Code session. Only its role changes, that is,
what it is asked to do. A **lead** is an agent that talks with you and follows everything, a **coordinator** an
agent that leads one mission, a **worker** an agent that does one task in one project. [Who is who](../guides/roles.md)

The middle of the screen is a tree: the lead on top, a branch for each mission, and a card for each agent. A card
keeps its place whatever its agent does, and what the agent runs is listed under it.

The films of this guide are taken in a narrow terminal, so that you can read them on a phone. A wider one adds the
list of your agents on the left, and more lines on each card.

Four keys are enough for now: `M` gathers what the agents ask you, `R` the work they finished, `?` lists the keys of
the screen you are on, `q` closes. A capital letter means `shift`: `M` is `shift` and `m`.

![volee opens on invented agents, shown as a tree of cards. The selection goes up to the mission refunds, then back down to refunds-api, which asks for a permission. M opens Messages on its request, Escape closes it, and the tree is back.](../../../../public/films/look-around.webp)
*`M` opens on the agent you selected, when it wants something from you. `esc` always comes back.*

**You will see** your own terminal again after `q`, and nothing has changed on your machine.

## Open volee for the first time

```sh
volee
```

Type it where you like. The first time, a few short screens open. Nothing changes in your settings or your projects
until you agree.

1. **The language of the AI.** One field: the language your agents write to you in. It holds what volee guesses.
   `↵` keeps what is written, `esc` passes. The screens of volee itself stay in English.
2. **What it found.** Your agent, git, and how many projects an AI has worked in.
3. **The colors.** Pick a theme; the screen changes as you move.
4. **Good practice.** What volee may do by itself. Three choices: *volee looks after it*, *volee proposes*, *never*.
   The cursor is on *volee proposes*: volee then does nothing by itself, it only advises, and one key says yes.
   [What each choice does](../guides/good-practice.md)
5. **Your choices.** *connect volee to Claude Code* is ticked: volee adds its own lines to
   `~/.claude/settings.json`, so that your agents tell it when they wait for you. The
   *automatic review* is not ticked: a second AI that reads each finished work, on your Claude
   quota. `space` ticks or unticks, `o` shows the files, `↵` then `y` writes.
6. **Your projects.** An AI can list them for you, on your Claude quota. It lists your folders and reads only the
   files that describe a project: volee refuses the rest, whatever your own settings allow
   ([what it can read](first-start.md#what-it-can-read)). It starts in an empty folder of volee's own, and Claude
   Code asks once whether you trust that folder: `t` opens its question in volee, and the answer is yours. You
   validate the list. Or press `m` and tick the projects yourself, without an AI.

**It says *No project seen*?** It lists only those where an AI has worked. `↵` goes on. Add yours
later from a terminal, with its folder: `volee repos add ~/practice`.

If sessions are running, or if you have no lead yet, another screen follows: **your
sessions**. The line *Create your lead* is ticked. A lead is an agent that hands out work to
others, and starting one uses your quota. You do not need it today: put the cursor on that line and press
`space` to untick it. Nothing starts before you press `↵` on this screen. With nothing ticked, `esc` goes on, and `↵` does not.

The last screen says *you're set*. `↵` opens volee.

**You will see** the main screen, with your agents. If none is open, the screen says so, and how to
start one.

**Is Claude Code connected?** In another terminal, run `volee doctor`: the line `hooks` says `the
account's hooks cover every session`.

What does volee look at, and what can this AI read? [The first start](first-start.md), in detail.

`esc` leaves at any step, and `space`, `u`, `s` lets you change the list later. The automatic review stays off
until you tick it: to change it later, press `,` and go to *automatic review*.

**Prefer the command line, or a single project?** `volee agents setup --dry-run` says what
would be written, `volee agents setup` writes it, and with `--project .` it does so for the
project you are in only.

## Read the screen

- **The top line** names who waits for you, and since when. When nobody does, no agent is
  held up. On the right, it counts the finished work that you did not read yet.
- **On the left**, your agents, each with its state. In a terminal under 100 columns, this list is hidden: `tab` opens it.
- **In the middle**, your agents again, as a tree of cards that shows who works for whom. `v` turns it into a list,
  one line for each agent, and back.
- **The bottom line** gives the keys: `M` Messages (who waits for you), `R` To review (finished work), `J` Journal
  (what was decided), `W` Worktrees (the copies agents work in), `H` History (the missions you closed).

With two leads or more, the tree shows one lead at a time. A row of tabs names them, and `]` and `[` go from one
to the next. [Every key, screen by screen](../reference/keys.md)

Three signs to know: a red `◉` waits for you, a yellow `◐` would like your opinion and goes
on, a green `✓` has finished. [All the others, and what to do](../reference/signs.md#the-state-of-an-agent).

**You can talk to an agent whenever you like**, whether it waits for you or not. `↵` opens the
conversation of the selected one. You read it, and nothing you type reaches
the agent. `i` lets you write to it, `ctrl+q` stops writing, and once more closes it. The
bottom edge of the window lists its keys, and the last line of the screen says in words who
receives what you type: volee, or the agent.

`w` writes to the selected agent without opening anything: one message, that volee hands over.
Take `i` for a conversation, `w` for a word in passing.

## Answer your first request

In some [modes](../reference/agents.md#permission-modes), an agent grants permissions by itself, and volee
has none to show. So start one that asks. Leave volee open, open a second terminal, and go to one of
your projects:

```sh
cd ~/practice
claude --permission-mode default
```

In a new folder, it first asks whether you trust it: choose *Yes, I trust this folder*, then `↵`. Then ask it: "create an empty file named try.txt with touch".

1. In volee, the top line names that agent.
2. `M` opens Messages, where all that waits for you is gathered. Its request is there, with the
   command as it is.
3. `1` chooses *Allow, this time only*, `2` chooses *Deny*. Nothing leaves yet.
4. `↵` sends. For five seconds, `u` takes your answer back.

**You will see** *It arrived* in Messages, then the agent go on. In the second terminal, it says that
the file is there. It was only a trial, so delete it: `rm ~/practice/try.txt`.

![Messages opens on an agent that asks to run make migrate. Allow, this time only is chosen, then sent. A bar counts five seconds, and volee says that the answer arrived.](../../../../public/films/answer-a-permission.webp)
*`1` only chooses. After `↵`, the answer waits five seconds before it leaves: `u` takes it back. The film cuts that wait, where the picture darkens.*

Messages is a shortcut, not the only way. The agent asks in its conversation at the same time:
here, in the terminal where you started it. Answer where you like: the first answer wins. With an
agent started from volee, `o` in Messages, or `↵` on the main screen, opens that conversation, and `i`
lets you answer there.

## Give an agent something to do

Press `space`, `a`, `w`, one after the other. Say what you want, in your own words. `tab` goes to the line
`repository`: check the project there, `←` `→` change it. Yours is not there? Press `→` until *a path*, then `tab`,
and type its folder, such as `~/practice`. volee finds a name, and shows the command under **WILL RUN**. `↵` runs it.

![The menu opens with space, then a and w. In the window of a new mission, a sentence is typed: Show the empty state. The name show-empty-state comes by itself. After Enter, a new card is in the tree.](../../../../public/films/launch.webp)
*volee finds the name in your words. The demo starts nothing, and says so: for real, the conversation of the agent opens.*

Start small: "add a line about installation to the README, and commit it".

Later, if you choose to have a lead, an agent that talks with you and follows everything, it does the same from a
sentence of yours. [Work with a lead](../guides/work-with-a-lead.md)

The agent works on a separate copy of your project: your own files do not move. That copy is in a new folder of
the project, `.claude/`, which `git status` then shows. The agent opens
inside volee. If it asks whether you trust the folder, choose *Yes, I trust this folder* there. Come back to talk to it when
you like, with `↵` then `i`.

**You will see** its card in the tree, which says `working`. In the list on the left, it is under *MISSIONS*: that is
what volee calls work you hand out.

One agent is enough to start. For the day you want several: [Who is who](../guides/roles.md).

## Read its work, then merge

To merge is to bring its work into your main branch. **Here, nothing is merged until you press
`m`, then `y`.** (Once you set one up, a [rule or a lead](security.md#who-can-say-yes) can merge too.)

When the agent has committed and finished its turn, the top line says `✓ 1 to review`. `R` opens **To review**,
with its work on one line. **You will see:**

- **What the work is**, in three parts: what was asked, what the agent says it did, and what volee checked
  itself.
- `↵` shows the changes, file by file, as a pull request is read. `esc` closes them.
- `m` opens the whole work first: its summary, how risky the change looks, its files, and **what was left open**,
  if there is something: a step not done, tests that failed. *no test run seen*, beside the files, means that
  volee saw nobody run the tests.
- `f` asks for a fix, in your own words.

In the demo of the home page, or in `volee demo`, you may have merged another way. It is the same merge. From
To review, `↵` opens the changes, `d` ends the review, `2` says *Nothing to report, and merge*, and `y` merges.
That way reads first, where `m` goes straight to the merge. Both end on the same `y`.

![To review opens with R. It lists three finished works and shows the first one, docs-fix, in three parts: what was asked, what the agent says it did, and what volee checked itself. Escape goes back to the tree.](../../../../public/films/to-review.webp)
*One window for finished work. `DONE` is the word of the agent, `TO KNOW` is what volee checked itself.*

**Is it only on your machine, like the practice one?** When you are happy with the work, press `m` on the open work, then `y`.

**Is the project on GitHub?** Its work goes in through a pull request, and volee needs `gh`, GitHub's
command, signed in.

1. An agent that volee started is told not to push. Press `w` and ask it: "push your branch and open a
   pull request".
2. When it says that it is done, open its work again: `R`, then `m`.
3. `m` again, then `y`.

**Is it on another code host**, such as GitLab? [You merge it
there](../reference/code-hosts.md#on-gitlab-or-another-host).

**You will see** `Merged`, with the name of the branch it went into. volee merges exactly what you read, and
merging deletes no branch.

Your own files:

- **Only on your machine:** they now hold the change. It is the first time they move.
- **On GitHub:** they have not moved. `git pull`, on your main branch, brings the change.

## If you stop here

`q` closes the screen. Your agents go on, and `volee` brings it back. The mission stays on the screen
until you [close it](../guides/tidy-up.md#close-a-mission).

To take volee's lines out of your agent's settings: `volee agents remove`. To remove the
rest too: [Remove everything](security.md#remove-everything).

**Next:** [your way of working](../guides/your-way.md) says what you can add, and what you can do without.
[Is it safe?](security.md) says what volee reads, writes and sends.
