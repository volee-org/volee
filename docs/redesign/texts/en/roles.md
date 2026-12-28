<!-- Page 10 of plan.md. Written for 0.30.0. Proofs in ../../home-texts/proofs.md,
     "Roles". The drawing is a sketch: it will be a real picture, with this text as its
     description. "Make a role yours" stays last: it is the part that can grow. -->

# Roles

After this page you know who does what when several agents work together, and which role to take,
if any.

**Roles are optional.** One agent, with no lead and no coordinator, works very well. Start there.

| What you need | The role to take |
| --- | --- |
| One thing done, in one project | One **worker** |
| One goal too big for one agent, or over several projects | A **coordinator**, which starts the workers |
| Several goals, over days, from one conversation | A **lead**, which opens a mission for each |
| To go on with a session you opened yourself | None: it is **on its own**, and volee shows it too |

## One example, from start to end

You want customers to be refunded. The site needs a button, the API needs a route.

1. **You tell the lead**: "add refunds to the site and to the API".
2. **The lead** opens a mission, `refunds`, and starts a coordinator for it.
3. **The coordinator**, also called `refunds`, makes two parts and starts two workers.
4. **The workers** write the code: `refunds-api` in the API, `refunds-web` in the site, at the same
   time.
5. `refunds-api` wants to run `make migrate`. **You** get the request, in Messages and in its conversation.
   The coordinator hears of it, and cannot answer it.
6. Each worker commits and stops. volee tells the coordinator, which checks and gives the next step.
7. When all of them rest, volee tells the lead, and the lead tells you.
8. **You** read one change for the API and one for the site, and you merge each.

```text
                     you
                    |   ^
      "add refunds" |   | "both are ready to read"
                    v   |
                    lead
                    |   ^
        the mission |   | its report
                    v   |
                  refunds                 the coordinator
                 |  ^  |  ^
        one part |  |  |  | their reports
                 v  |  v  |
          refunds-api  refunds-web        the workers


   A permission, or finished work: from any of them straight to you.
```

The reports go up by themselves: volee writes them, and wakes the agent above if it rests.

**You can talk to any of them, at any time**: a worker as well as the lead. The roles say who hands
out the work, not whom you may open.

**With a smaller task, take a floor away.** Without a lead, you give the work to a coordinator.
Without a coordinator, you give it to a worker.

## Three kinds of "cannot"

The parts below keep them apart, because they do not protect you in the same way:

- **volee refuses**: the request reaches volee, which says no.
- **It is told not to**: a written instruction. Agents usually follow it. volee does not check.
- **Nothing stops it**: neither of the two. What is left is the permission your agent asks you for.

volee recognizes who asks. That stops an agent that goes too far, [not a program made to pass for
you](security.md#what-volee-cannot-prevent).

## The worker

**What it is for.** It does the work: one task, in one project, on a copy of its own.

**When to take one.** For any task you can say in a few sentences.

**When to do without.** Your own session in a terminal is enough for a quick question.

**What it does.** It writes the code, runs the tests, commits, then stops with a short report. It
goes on when you give it the next step, and remembers what it did.

**What it cannot do**

- *volee refuses*: merging, closing a mission, answering for you, changing its own settings.
- *It is told not to*: push, merge towards your main branch, or delete a branch.
- *Nothing stops it*: starting another agent, which uses your quota. Nor does volee lock files: a
  command that you allow can write outside its copy.

**One exception: the release of a version.** The worker that does it pushes, tags, publishes and
installs. volee checks who starts the release: only you, or the lead above. Then the worker is told
to ask for your yes before each of these steps, and volee does not check that it did. If you let the
lead answer questions for you, its yes counts there too.

**Whom it reports to.** The agent that started it. If that is you, volee shows you.

**How to start one.** `space`, `a`, `w`. [Give work to an agent](give-work.md)

## The coordinator

**What it is for.** It runs one mission: it makes the parts, starts the workers, checks what they
deliver, and settles things between them.

**When to take one.** One goal needs several agents, or touches several projects.

**When to do without.** The parts follow one another anyway: a single worker does them in turn, and
knows what it did before.

**What it does.** It gives each worker its task and its files, reads the reports, decides when two
want the same file, and ends those that have delivered everything. It ends with its mission.

**What it cannot do**

- *volee refuses*: merging, closing its own mission, answering for you, changing an agent's model.
- *It is told not to*: edit code, push or publish without your yes, go over three workers at once
  without your yes.
- *Nothing stops it*: writing a file with a terminal command. volee starts it without its three
  editing tools, and leaves it the terminal, which it needs.

**Whom it reports to.** The lead that started it. If you did, it reports to you.

**How to start one.** `space`, `a`, `m`, then tick the projects.

## The lead

**What it is for.** You tell it what you want when there is a lot going on. It hands out the work,
follows it, and tells you where things are.

**When to take one.** You follow more than two or three agents, or several goals at once.

**When to do without.** For a single goal, a coordinator is enough.

**What it does.** It opens a mission for each thing you ask, with one worker or a coordinator. It can
merge, tidy or close for you, when you ask it to. It stays when a mission ends.

**What it cannot do**

- *volee refuses*: answering a permission, changing what an agent may do without asking, merging
  work that is not under it or whose last tests failed. It also refuses its answer to a question,
  unless you [turned that on](work-with-a-lead.md#let-it-answer-questions-for-you).
- *It is told not to*: change any file, in any way, push, or merge and close without your request.
- *Nothing stops it*: writing a file with a terminal command, as for the coordinator. And volee
  cannot check that you asked for a merge: it writes down who did it.

**Whom it reports to.** You.

**How to start one.** `space`, `a`, `l`. [Work with a lead](work-with-a-lead.md), with the whole table
of [what it may do in your place](work-with-a-lead.md#what-a-lead-may-do-in-your-place).

## Two more words on the screen

**On its own.** A session that you opened, tied to nobody. Its requests reach you like the others,
and nobody gets its reports. It is a place like any other, not something to repair.

**Subagent**, `◇`. A helper that an agent starts inside its own session. volee does not create it,
and gives it no role. It shows it under its agent: what it does, for how long, and how it ended.

## Make a role yours

**Its place.** Select a session and press `L`: under a lead, in a mission, as a lead, or on its own.
Nothing is typed into it. It is told its place, in one sentence, in its next turn.

A session you make a lead this way gets the rights of a lead. It keeps its editing tools, and gets
none of the instructions below.

**Its model and its effort.** For an agent started by volee. Choose them when you start it. The window
of a coordinator also has those of the agents it will start. Later: select the agent, then `,` and
`tab`. [What the change does to it](give-work.md#change-its-model-or-what-it-may-do)

**What it may do without asking.** Its permission mode, in the same window. Only you can change it.

**Who answers its questions.** *the lead answers for me*, in the settings (`,`), for all of them. For
one agent, the same choice is in its own window.

**How it works in your project.** volee adds its instructions to those your agent already reads in
your project. For Claude Code, that is the `CLAUDE.md` file. Write your habits there, and commit it:
a worker starts from what is committed.

**For one task only**, say it in your request: "one agent at a time", "small commits". A lead and a
coordinator are told that what you say about how to work comes first, and to pass it on.

### Read what volee told it

For each agent it starts, volee writes the instructions in a file, before the start:

```text
~/.local/state/volee/daemon/briefs/<name>-<id>.md
```

It is plain text: its role, who is above it, where to ask, what it must not do, and the commands it
may use. That of a lead also lists your projects, with their folders.

- Your request is not in it, except for a coordinator, whose objective is.
- A `.json` file beside some of them holds the settings of that start.
- A session you placed with `L` has no such file.

The wording comes with the program, and no setting changes it. What you can change is above.

## Next

[Work with a lead](work-with-a-lead.md), if you need one. If not, [tidy up](tidy-up.md).
