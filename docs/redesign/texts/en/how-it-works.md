<!-- Page 4 of plan.md. Written for 0.30.0. Proofs in ../../home-texts/proofs.md, then
     facts.md. The drawing below is a sketch:
     it will be a real picture, with this text as its description. -->

# How it works

After this page you have five words and one drawing in mind. They are enough for
everything else.

## One drawing

```text
   your agents                 volee                      you

  +-------------+   tells   +-----------+   shows   +--------------+
  |   agent     | --------> |           | --------> |              |
  |   agent     | --------> |  daemon   |           |  volee, in   |
  |   agent     | --------> |           | <-------- | your terminal|
  +-------------+ <-------- +-----------+  answers  +--------------+
                   answer        |
                                 | asks
                                 v
                         git, and your code host
```

Your agents tell volee what happens. volee shows it to you. Your answer goes back
by the same way. You can also open any agent from volee and talk to it, whether it
asked something or not. For everything about the code, volee asks git, and
[your code host](code-hosts.md) when it can.

## Five words

**Agent.** An AI at work on your code, in a session of its own. One you opened
yourself counts as much as one volee started. The agent volee supports today is
[Claude Code](agents.md#claude-code).

**Daemon.** The small program that listens, in the background, on your machine
only. You never look at it. What you look at is volee's screen, in your terminal.
Close that screen when you like: your agents and the daemon go on.

**Decision.** Something that waits for you: a permission ("may I run this
command?"), a question ("which of these two?") or finished work to read. volee
gathers them in one place, so that nothing gets lost. You can answer there, or in the
agent's own conversation: the first answer counts. An agent can also ask for your
opinion, and go on without waiting.

**Mission.** Something you want done: a goal, and the agents that work on it, each
in its own copy of the project. A mission can have a single agent.

**Lead.** An agent that hands out the work instead of doing it. You tell it what you
want. You need none to start.

That is all you need. When several agents work together, [the roles](roles.md) say who does what.

## A story

1. You ask for a login page. An agent starts, on a branch of its own.
2. It wants to install a package, and asks for a permission. volee holds the
   request and shows it to you. The agent waits.
3. You allow it, once. The agent goes on.
4. It stops, with three commits. volee reads git and shows you the work: what
   changed, how risky it looks by simple rules, what is not done.
5. You ask for a correction. It comes. You merge the commit you read.

At step 2, had you been at lunch, nothing would have been decided. The request would
have waited, in the agent's own terminal and, for an hour, in volee too.

## Two ideas behind it

**Watch, do not own.** Your agents are not children of volee. Close volee, stop
it, remove it: they go on.

**Prove before removing.** Before volee puts away an agent's copy of the project,
it checks that no work would be lost: what git has not saved, and files git ignores
that no build makes again. Otherwise it keeps it, and says why.

*How to check: with an agent at work, run `volee daemon stop`. The agent goes on
in its own terminal.*

## Next

[First steps](../../home-texts/first-steps.en.md), or [Is it safe?](security.md) To know how it is
built, see the architecture pages at the foot of this site.
