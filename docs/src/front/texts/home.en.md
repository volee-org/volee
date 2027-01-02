<!-- The home page, in the order it is read. Read again for 0.34.0: every claim is read in
     the code, a decision or the CHANGELOG. The words in `code` are those of the screen.
     "Supported agent today" stands beside the install command, always in sight: nobody
     installs volee without knowing it. -->

# volee, the control tower for your coding agents

volee is a coding agent orchestrator for your terminal. It shows which agent needs you, gathers
what waits for your answer, and checks before it merges a work. Each agent volee starts works in
its own copy of your project, and you can open it and talk to it when you like.

*Free and open source. macOS and Linux.*

Supported agent today: Claude Code.

volee is in beta: it is used for real every day, but nothing is final. [What that means](what-volee-is.md#volee-is-in-beta)

Buttons: **Play the demo** · **Install**

## See it work

### 1. An agent waits for you

Red tells you: `search-spike` has had a question for 4 minutes. You can open it and answer
there, as you open any agent. The others go on working, and your silence approves nothing.

### 2. You talk to an agent

You can talk to an agent volee started at any time: `refunds-web` is at work, and is not waiting for you.
`↵` opens its conversation, to read. `i` lets you write, and it gets to what you ask. `ctrl+q`
stops writing, `esc` goes back to the tree.

### 3. You see everything that waits

`M` opens Messages. Messages gathers in one place what waits for your answer, from every agent. You
can answer here, or in the conversation. For `search-spike`, `1` chooses and `↵` sends. For
five seconds, `u` takes it back. Then it goes on, with your answer.

### 4. You give your opinion

`refunds-web`, the one you talked to, would like to know which words you prefer on its button.
It is yellow: it is not blocked, so nothing is late. Choose, or write your own words. An
opinion is never a permission.

### 5. You read the change

`docs-fix` has finished. `R` opens To review: what you asked, what it says it did, and what
volee checked. `↵` opens the review window: the files, and the change beside them. Nothing has
reached `main` yet. Something wrong? `f` asks for a fix.

### 6. You merge

`d` ends the review where you read it: `2` says you have nothing to report, and asks for the
merge. volee shows the exact commit, where it goes and its risk: low, because it only touched
documentation. `y` merges it, `esc` changes nothing. If the branch has moved since, volee
refuses. The branch stays, and the journal keeps the trace.

## The problem

One agent is easy to follow. With four, in three projects, you go from terminal to
terminal. One has been waiting ten minutes for your answer. Another has finished, and
you do not know what it changed. The last two may be editing the same file.

The agents write fast. What runs short is your attention. volee answers three questions
at any time:

- **Who is waiting for me?** By name, and since when.
- **What is finished?** With what changed, and what was left open.
- **Who is working on what?** And for whom.

## Good practice, looked after for you

Once several agents work for you, a few rules save your time and your quota. Most are in Claude Code's
own documentation. volee looks after them for you: it proposes, or does it where you chose so, and you
can turn each one off.

| Without volee | With volee |
| --- | --- |
| When one agent works for another, each message it sends makes the other one send its whole conversation again, and that counts in your quota | Where you chose it, a message that asks nothing waits until the other agent takes a turn anyway |
| The largest model for every task, or a model changed halfway | A model and an effort proposed when you start an agent, from the words of its task. Yours always wins |
| Two agents change the same file, and you learn it at the merge | Each agent has its own copy of the project. volee says it when you start one on a file another already has, and tells both when it sees it later |
| An agent tries a third way, then a fourth, in silence | The instructions volee gives an agent with its task tell it to stop after two failed tries and to say so. volee then proposes to give that task to a fresh agent |
| An agent that runs the others for days sends days of conversation again each time it takes a turn | volee proposes a fresh conversation for it, which starts from what was decided. The earlier one is kept, and you can go back to it |

[Each practice, and how to turn it off](guides/good-practice.md). [How we measured, and what goes
against volee](project/how-we-measured.md).

## It finds your projects, you choose

1. volee looks at which tools are there, and where an AI has already worked.
2. If you want, an AI completes the list. It has no tool to edit a file.
3. You validate each project. Nothing is added before that.

[The first start, screen by screen](start/first-start.md)

## Your way of working

**Start your agents as you do today, and volee shows who needs you.** You can stop there. The rest
is there if you want it, and none of it is a step to reach.
Lead, coordinator, worker: each one is an agent, the same Claude Code session. Only its role changes: what it is asked to do.

- **One task.** You talk to one agent, as you do today.
- **Several unrelated tasks.** They can each have a **worker**, an agent that does one task, in its own copy of the project, so
  that they do not get in each other's way.
- **One mission, without a lead.** A goal too large for one agent, or over several projects: you open the
  mission yourself, and its **coordinator** shares it out between workers.
- **Several goals.** A **lead** follows all your missions at once: an agent you talk to, which opens them for
  you, tells you where things are, and does not code.

Whatever you choose, a permission comes straight to you, and you can write to any agent.
[What you can add, and what you can do without](guides/your-way.md)

Why share the work out? Each agent keeps only its task in mind, and the lead follows the whole from short reports.
It also uses more of your quota, and a small task is better with one agent:
[a day with a lead, from a wish to a merge](guides/work-with-a-lead.md).

## One work, from a sentence to a merge

The screens are those of volee 0.34.0, in an invented project. The agent is played from a script: no AI model ran. The band above the screen is not part of volee: it says the step and its keys.

1. **Launch a work**: `space`, `a`, `w`, your sentence, `tab`, `→` to choose the project, `↵`. volee shows the command it will run, then runs it. Once you have a lead, you say the same sentence to it and it opens the mission: both give the same mission.
2. **The agent works**: `esc` leaves its conversation, which volee opens after a launch. Its card says what it is doing.
3. **It asks, you answer**: `M`, then `1` and `↵`.
4. **Its work is finished**: `esc`, then `R` opens To review.
5. **Read the change**: `d`, then `tab` from file to file.
6. **Write a remark on a line**: `j` to the line, `c`, your remark, `↵`, then `d`, `↵` and `↵` to send it.
7. **It corrects, you merge**: `esc`, `R`, then `m`, `m` and `y`.

## One mission, one branch

When you give work from volee, it goes into a **mission**: one thing you want done. Press `space`,
`a`, `w` and say what: volee shows the command it will run, then starts one agent on a separate copy of your project.

With a lead, you say it to the lead instead, and it opens the mission: the same one.

For something larger, the lead, or you with `space`, `a`, `m`, can share it between several agents. However many they
are, a mission has **one branch per repository**. The first agent works right on it, and the
others deliver to it. When two changes meet, the second agent to
deliver settles the conflict, not you. Once everyone is done, you read one change per
repository, and you merge it once.

## A question, or just your opinion

**A blocked agent**, red `◉`, cannot go on without you. It comes before everything else, and
a question also plays a sound. Answer in its conversation, or in Messages, which gathers them
all: the first answer counts. Your silence is never a yes.

**An agent that would like your opinion**, yellow `◐`, goes on working. It can show you a
page, a picture or a file. It comes after those that are blocked, with no sound unless you
want one. Here too, you can simply tell it.

## Before anything is merged or deleted

- **You merge what you read.** If the branch has moved since, volee refuses.
- **No automatic merge** unless you turn it on, project by project, and never for a change
  your rules call high risk.
- **No forced removal.** An agent's copy of the project stays while it holds uncommitted work
  or an agent. Files that git ignores keep it too, unless you accept to lose them or a build
  makes them again.
- **No `git push`** from volee itself.

**The limits.** volee is not a sandbox: an agent can do whatever its own permissions allow,
and in a mode that grants them without asking, such as `auto` in Claude Code, volee sees no
request. A “lead”, an agent you put in charge of others, can merge their work: it is told to
do so only when you ask. [Is it safe?](security.md) says all of it.

## Set it your way

`,` opens the settings. You choose what calls you: which sounds, a notification, a
reminder, quiet hours. What decides in your place, or uses your quota: the automatic
review, and whether a lead may answer questions for you. How it looks: the theme, the
animations. A change holds at once. `tab` goes to [good practice](guides/good-practice.md), and `S`
opens the settings of the selected agent: its model, its effort, its permission mode.

Prefer a file? `config.lua` says the same things. What you choose in volee wins over its line, and
volee never edits that file once it is there:

```lua
-- ~/.config/volee/config.lua
return {
  repos = {
    api = { path = "~/code/api", base = "develop", merge = "squash" },
  },
  review = { auto = false },                 -- no AI review unless you ask
  sound  = { quiet_hours = "22:00-08:00" },
  lead   = { answers = false },              -- questions wait for you
}
```

## What it works with

| Agent | What works |
| --- | --- |
| **Claude Code** 2.1.330 or later | Everything on this page. [What volee does with it](agents.md#claude-code) |

| Terminal | What works |
| --- | --- |
| **Any terminal** | Everything on this page. An agent started from volee opens inside volee. For one you started yourself in another window, you see its state, `w` writes to it, and you can answer it from Messages; to open its conversation too, [move it to the background](agents.md#the-background) first |
| **Rex, tmux, tuios, herdr** | You also read and write to the agents that run in their panes, and `p` takes you there |
| **Zellij** | Like any terminal: volee cannot take you to a pane |

| Your project | What works |
| --- | --- |
| **On GitHub** | Everything on this page. volee merges the open pull request through `gh`, GitHub's own command |
| **On another code host**, such as GitLab | Everything but the merge: you do it there. [What changes](code-hosts.md) |
| **Only on your machine** | Everything on this page. The merge is made there, with no pull request |

## When you step away

After five minutes without a key, your agents become small birds in a great oak: the one
at work weaves its nest, the one that waits for you turns bright pink and calls. It is only there
for the pleasure of it: any key brings your screen back, `b` opens it when you like, and
you can turn it off. [The birds, state by state](guides/birds.md)

## Install

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

- **macOS**, Apple Silicon or Intel.
- **Linux**, x86_64 or ARM64, with glibc 2.35 or later (Ubuntu 22.04, Debian 12).
- **git** 2.40 or later, and [your agent](agents.md).
- `gh`, signed in, to merge projects that are on GitHub. On [another code host](code-hosts.md),
  you merge there.

No Windows version. To look before you connect anything, `volee demo` opens the real
interface on invented agents: it starts none, and costs nothing.

**You connect your agent once.** The first time, `volee` looks at your machine and asks
before it writes anything. With your yes, it adds its own lines to your agent's settings. Then
start your agents as you always do: they show up in volee. [First steps](first-steps.md)
goes from here to your first merge.

## Questions

Who merges, what happens with conflicts, how volee is tested: [more questions](questions.md).

### Does it send my code somewhere?

volee has no server and no account. But it runs `claude`, with your own Claude account. The start of each agent's
task goes to Anthropic, to write the line that says what the agent is for. A finished change goes there too when
you ask for an AI review or for an explanation of it, or each time a work finishes if you turned that on: on a new
installation, neither starts by itself. An installation from before 0.31.0 keeps the automatic review on. A report,
a message, your opinion or the next task goes there as well, when volee gives it to an agent at rest: of these, only
the reports can be switched off. What is named before them can all be switched off.

### Does it use my tokens?

Watching your agents: no. These use your Claude quota: that line about each agent (a short
call to a small model), AI reviews and the explanation of a change, and the help of an AI at the first start if you accept
it. And whatever reaches a resting agent starts it again: a message, a report from an agent
under it, the next action of a mission.

### Do I need tmux, or another multiplexer?

No. volee works in a plain terminal. If you already use Rex, tmux, tuios or herdr, it
finds your agents in their panes.

### What happens if I close volee?

Your agents go on. `q` closes the screen, and a small program stays in the background to
keep track. If that program stops too, your agents ask their questions in their own
terminals, as if volee did not exist.

### Can I remove everything?

Yes. `volee agents remove` takes its lines out of your agent's settings and leaves yours.
Then you delete the program and two folders. Your projects, your branches and the copies
agents worked in stay. [The commands](security.md#remove-everything).

### Do I have to change how I work?

No. Start your agents in your projects as before, and volee shows them. Missions and
leads are there for the day you want them.

### Can an agent answer in my place?

Never for a permission. For questions, only a lead, only for the agents under it, and only
if you turned that on: it is off at first. volee checks which program is calling. That stops
an agent that oversteps, not a program made to pass for you.
