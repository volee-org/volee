---
title: Answer an agent
description: Answer what an agent asks, from where you are, and what happens when you do not.
---

## Two ways to answer

**In its conversation.** You can open any agent and [talk to it when you
like](give-work.md#talk-to-it-when-you-like). When it waits for you, its question is there, as the
agent itself shows it: `↵` opens, `i` lets you answer. Your answer leaves at once. Then `ctrl+q`
stops writing, and once more closes the conversation.

**In Messages.** `M` (`shift` and `m`) gathers all that the agents want from you, so that nothing gets lost. You see
in one place who waits and for what, and you can answer there without opening them one by one. It
is a shortcut, not a step you have to take.

A request is in both places at the same time. **The first answer counts**, and the other side
closes by itself.

## Answer from Messages

1. `M` opens it. You see the request you select, whole, and all that waits under **TO ANSWER**: a list on the
   left, or a row of signs at the top in a narrow terminal. Finished work is not there: it holds nobody up, and
   [`R` has it](read-and-merge.md).
2. A digit chooses an answer. Nothing has left yet.
3. `↵` sends it.
4. For five seconds, `u` takes it back.

`n` goes to the next request. The one you leave comes back later. `o` opens the conversation of the
agent, to answer there or to see what led to its question.

A request that leaves the list while you are on it says why, as volee sees it: `working`, or `its mission is
closed`.

![Messages opens on an agent that asks to run make migrate. Allow, this time only is chosen, then sent. A bar counts five seconds, and volee says that the answer arrived.](../../../../public/films/answer-a-permission.webp)
*`1` only chooses. After `↵`, the answer waits five seconds before it leaves: `u` takes it back. The film cuts that wait, where the picture darkens.*

## Allow or refuse a command

You read the command as the agent wants to run it. In Messages, when volee knows for certain what
it does, such as deleting a folder, it says so under it. When it says nothing, it does not know:
read the command.

| Answer | What it does |
| --- | --- |
| *Allow, this time only* | This command, once |
| *Deny* | The agent is told no, and may try something else |
| *Allow, and do not ask again* | Your agent writes a rule and stops asking for what the rule covers. The rule is under the answer: read how wide it is |
| *Answer it in its own terminal* | volee no longer handles it. The agent goes on asking there |

To refuse and say why from Messages, press `i` and write. Your words are the reason it gets.

Never see a permission? Your agent may be in a
[mode that grants them by itself](../reference/agents.md#permission-modes).

## Answer a question

In Messages, the same keys. `i` answers in your own words, whatever the choices are.

- **Several answers allowed:** a digit ticks one, and ticks it off. `↵` sends them.
- **Several questions at once:** `↵` keeps each answer, `h` and `l` go back and forth. At the
  end you read them all again, and one last `↵` sends them together.

![In Messages, an agent asks which search index to try first, with two answers. The second one is chosen and sent, and volee says that it arrived.](../../../../public/films/answer-a-question.webp)
*On the top line, one agent less waits for you as soon as you send. The film cuts the five seconds, where the picture darkens.*

Not sure what it is about? `c` shows the last thing the agent said, and `o` opens its conversation.

**You want to talk about something else first?** An open question takes the place where you write to
the agent. Answer it, in your own words if you like, then go on. A message sent with `w` waits until
the question has its answer.

## Give your opinion

A yellow `◐` marks an agent that would like to know what you think and has not stopped. It is
never urgent.

- `e` opens what it wants to show you: a page, a picture, a file.
- A digit or `i` answers, `↵` sends. It gets your answer as a message.
- `x` sets it aside. Nothing is sent, and the agent goes on.
- Or simply tell it, in its conversation or with `w`: what you write to it counts as your answer.

An opinion is never a permission, and the agent is told so.

<!-- PICTURE: Messages on an opinion, with the address behind "e".
     Recorded screen: messages__tests__night_opinion_120x40. -->

## If you do not answer

**Nothing is decided for you.** The agent waits, in its conversation and in Messages.

volee holds a permission for an hour, and a question for a day. After that, or if volee stops,
only the agent's own conversation can take the answer. The request stays in Messages meanwhile, and
says so: `o` takes you to it.

One exception, off until you turn it on: [a lead](work-with-a-lead.md), an agent that talks with you and follows everything, [may answer questions](work-with-a-lead.md#what-a-lead-may-do-in-your-place)
for the agents under it. Never permissions.

<details><summary>You are in the conversation of another agent</summary>

A red badge, `FOR YOU`, shows in the last line with how many wait. `n` opens the request over the
conversation. If you are writing to the agent, press `ctrl+q` first: until then every key goes to
it, and the last line says so. `esc` gives the conversation back as it was.

</details>

<details><summary>An agent waits, but asked nothing</summary>

Some agents end with "tell me when I can go on" and no real question. volee reads it in their
last words, in English or in French, and says *seems to wait for you*. If the agent works for another
one, that one has five minutes to answer first. It is a guess. Open
the agent, or write to it with `w`: it gets your words at once.

`x` says that it was not waiting, from the tree or in its conversation. volee answers `Set aside`, and sends
nothing to the agent. The line comes back if the agent says it again.

A guess that nobody answered grows old. volee sets it aside by itself after 24 hours only if you chose so, in
[good practice](good-practice.md#an-old-guess).

A question that an agent asked the agent above it, and that nobody answered, comes to you too. That one is not a
guess, and volee never sets it aside.

</details>

<details><summary>You stopped an agent, and it did not go on</summary>

You press `esc` while an agent does what you just told it. If it does not go on within a minute, its card and
Messages say `interrupted`, with no sound: you may be writing what comes next.

In Messages, `1` tells it to go on with what you last told it, and `2` or `x` sets the line aside. The line leaves
by itself as soon as the agent works again.

</details>

<details><summary>An action that nobody does</summary>

In a [mission](run-a-mission.md), a step can be asked of a new agent that never comes, or that is gone. Messages
lists it under `NOBODY DOES IT`, and the top line counts it.

Each line says what was asked and why. You launch a new agent, drop the action, or give it to an agent that is
free, when there is one. volee gives none of them to an agent by itself, and they make no sound.

</details>

<details><summary>Its conversation does not open in volee</summary>

You opened that agent yourself in a plain terminal. Answer in that terminal, or in Messages. Once it
has your answer, you can [bring it into volee](../reference/agents.md#the-background).

[Another AI](../reference/agents.md#an-ai-that-is-not-in-this-list) that asks you a question has no conversation
in volee: answer it in Messages.

</details>

<details><summary>What you type while a request arrives</summary>

In Messages, a request that has just come takes no key for a moment: a letter meant for something else
answers nothing. You cannot send an answer either before the request was on the screen to its
end.

If a request would end within the five seconds, your answer leaves at once, and the screen says
so before. If you quit volee, the answers that wait leave at once too.

Quit with `q` or `ctrl+c`: volee waits until your answer has arrived. If you close the terminal window
instead, an answer of the last seconds may be lost, and nothing says so. The agent then goes on asking.

Closing Messages (`esc`) before `↵` forgets the answer you had chosen: choose it again when you come back. The words you wrote stay:
`i` takes them up again.

</details>

<details><summary>“Too late”, but the question is still in the terminal</summary>

It happens when a message reached the agent in its terminal while its question was there: volee
takes it for answered. Nothing is lost. Answer in the conversation.

</details>

## Next

It has finished? [Read and merge its work](read-and-merge.md). [Every key of Messages](../reference/keys.md)
