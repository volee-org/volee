<!-- Page 3 of plan.md. Facts: sections 2, 5, 6, 8. No key, no screen name. -->

# What volee is

After this page you can say what volee does, what it leaves to others, and
whether it is for you.

**volee is a control tower for your coding agents, in your terminal.** It shows
every Claude Code session on your machine, brings what waits for you to one
place, and helps you read the work before you take it.

## The problem

One agent is easy to follow. With four, one has been waiting for a yes for ten
minutes, another finished without a word, and you no longer know which terminal
it was in. The agents are fast. What runs out is your attention.

## What it does

- **It shows who is there.** Every session of your account, what it is doing and
  who it works for. You do not have to start your agents with volee.
- **It brings you the questions.** An agent asks for a permission or needs an
  answer: you see it, read what each answer does, and reply without looking for
  its terminal.
- **It prepares the reading.** When an agent has finished: what it says it did,
  what git says it changed, how risky that looks by simple rules (its size, the
  files it touches), and what it left open.
- **It takes the work when you say so.** You merge the exact commit you read. If
  the branch moved since, volee refuses.
- **It hands out work, if you want.** One agent on its own branch, or a small
  team with a session that leads it.

## What it does not do

- **It is not an AI.** The agents are Claude Code, with your account and your
  settings.
- **It is not a sandbox.** What an agent may do is decided by Claude Code's
  permissions. volee shows you the requests; it does not build a wall.
- **It does not decide for you**, unless you write a rule that says so. With no
  answer from you, volee allows nothing.
- **It is not a terminal multiplexer.** It works in a plain terminal, and beside
  tmux and a few others if you use one.
- **It is not a service.** There is no account to open and no server of ours. It does
  use your Claude account, a little, by itself: [what leaves your
  machine](security.md#what-leaves-your-machine).

## Is it for you?

| Yes, if | Not today, if |
| --- | --- |
| You often have more than one Claude Code session open | You use one session at a time, and that is fine |
| You work on macOS or Linux, in a terminal | You are on Windows |
| You use Claude Code | You mostly use another AI: it can ask you questions through volee, and nothing more |
| You want to read before you merge | You want agents that merge without you: volee can, for changes your rules call low risk, but it is not made for that |
| You accept a young program, before 1.0 | You need a version that promises not to change |

Do you use Claude Code's `auto` mode, where it answers its own permission requests?
Then none reaches volee. Questions and finished work still do.

## Next

[How it works](how-it-works.md): five words and one drawing. Or go straight to
[First steps](first-steps.md). Wondering what it does to your machine?
[Is it safe?](security.md)
