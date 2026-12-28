<!-- Page 4 of plan.md. Facts: sections 2, 3, 5, 6. The drawing below is a sketch:
     it will be a real picture, with this text as its description. -->

# How it works

After this page you have five words and one drawing in mind. They are enough for
everything else.

## One drawing

```text
   your agents                 volee                      you

  +-------------+   tells   +-----------+   shows   +--------------+
  | Claude Code | --------> |           | --------> |              |
  | Claude Code | --------> |  daemon   |           |  volee, in   |
  | Claude Code | --------> |           | <-------- | your terminal|
  +-------------+ <-------- +-----------+  answers  +--------------+
                   answer        |
                                 | asks
                                 v
                         git, and GitHub's gh
```

Your agents tell volee what happens. volee shows it to you. Your answer goes back
by the same way. For everything about the code, volee asks git.

## Five words

**Agent.** A Claude Code session. One you opened yourself counts as much as one
volee started.

**Daemon.** The small program that listens, in the background, on your machine
only. You never look at it. What you look at is `volee`, in your terminal: you can
close it and open it again, nothing stops.

**Decision.** Something that waits for you: a permission ("may I run this
command?"), a question ("which of these two?") or finished work to read. Claude
Code asks in its own terminal too: answer where you like, the first answer
counts.

**Mission.** Something you want done: a goal, and the agents that work on it, each
in its own copy of the project. A mission can have a single agent.

**Lead.** A session you talk to, which hands out the work instead of doing it. You
need none to start.

That is all. Two more words will come when you need them: a **worker** is an agent
that writes code in a mission, a **coordinator** runs one mission with several
workers.

## A story

1. You ask for a login page. An agent starts, on a branch of its own.
2. It wants to install a package. Claude Code asks for a permission; volee holds
   the request and shows it to you. The agent waits.
3. You allow it, once. The agent goes on.
4. It stops, with three commits. volee reads git and shows you the work: what
   changed, how risky it looks, what is not done.
5. You ask for a correction. It comes. You merge the commit you read.

At step 2, had you been at lunch, nothing would have happened: no yes, no no. The
request would have waited, in volee and in Claude Code's own terminal.

## Two ideas behind it

**Watch, do not own.** Your agents are not children of volee. Close volee, stop
it, remove it: they go on.

**Prove before removing.** Before volee puts away an agent's copy of the project,
it checks with git that nothing would be lost. Otherwise it keeps it, and says
why.

*How to check: with an agent at work, run `volee daemon stop`. The agent goes on
in its own terminal.*

## Next

[First steps](first-steps.md), or [Is it safe?](security.md) To know how it is
built, see the architecture pages at the foot of this site.
