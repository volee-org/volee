<!-- Page 7 of plan.md. Written for 0.30.0. Proofs in ../../home-texts/proofs.md,
     "Answer an agent". PICTURE: a note for the design says which screen to show. -->

# Answer an agent

After this page you can answer whatever an agent asks, and you know what happens when you
do not.

## Answer the one that waits

1. `M` opens Messages. The request is on the right, whole.
2. A digit chooses an answer. Nothing has left yet.
3. `↵` sends it.
4. For five seconds, `u` takes it back.

`n` goes to the next request. The one you leave comes back later.

<!-- PICTURE: Messages on a permission, with the list on the left, the command and its four
     answers. Recorded screen: messages__tests__night_permission_120x40. -->

## Allow or refuse a command

You read the command as the agent wants to run it. When volee knows for certain what it does,
such as deleting a folder, it says so under it. When it says nothing, it does not know: read
the command.

| Answer | What it does |
| --- | --- |
| *Allow, this time only* | This command, once |
| *Deny* | The agent is told no, and may try something else |
| *Allow, and do not ask again* | Your agent writes a rule and stops asking for what the rule covers. The rule is under the answer: read how wide it is |
| *Answer it in its own terminal* | volee lets go of it. The agent goes on asking there |

To refuse and say why, press `i` and write. Your words are the reason it gets.

Never see a permission? Your agent may be in a
[mode that grants them by itself](agents.md#permission-modes).

## Answer a question

The same keys. `i` answers in your own words, whatever the choices are.

- **Several answers allowed:** a digit ticks one, and ticks it off. `↵` sends them.
- **Several questions at once:** `↵` keeps each answer, `h` and `l` go back and forth. At the
  end you read them all again, and one last `↵` sends them together.

Not sure what it is about? `o` opens the agent's conversation, and `c` shows the last thing it
said.

## Give your opinion

A yellow `◐` marks an agent that would like to know what you think and has not stopped. It is
never urgent.

- `e` opens what it wants to show you: a page, a picture, a file.
- A digit or `i` answers, `↵` sends. It gets your answer as a message.
- `x` sets it aside. Nothing is sent, and the agent goes on.

An opinion is never a permission, and the agent is told so.

<!-- PICTURE: Messages on an opinion, with the address behind "e".
     Recorded screen: messages__tests__night_opinion_120x40. -->

## If you do not answer

**Nothing is decided for you.** The agent waits. It asks in its own terminal too: answer
there if you prefer, the first answer wins.

volee holds a permission for an hour, and a question for a day. After that, or if volee stops,
only the agent's terminal can take the answer. The request stays in Messages meanwhile, and
says so: `o` takes you to it.

One exception, off until you turn it on: [a lead may answer questions](work-with-a-lead.md#what-a-lead-may-do-in-your-place)
for the agents under it. Never permissions.

<details><summary>You are in the conversation of another agent</summary>

A red badge, `FOR YOU`, shows in the last line with how many wait. `n` opens the request over the
conversation. If you are writing to the agent, press `ctrl+q` first: until then every key goes to
it, and the last line says so. `esc` gives the conversation back as it was.

</details>

<details><summary>An agent waits, but asked nothing</summary>

Some agents end with "tell me when I can go on" and no real question. volee reads it in their
last words, in English or in French, and says *seems to wait for you*. It is a guess. `w`
writes to the agent. `x` says that it was not waiting.

</details>

<details><summary>What you type while a request arrives</summary>

A request that has just come takes no key for a moment: a letter meant for something else
answers nothing. You cannot send an answer either before the request was on the screen to its
end.

If a request would end within the five seconds, your answer leaves at once, and the screen says
so before. If you quit volee, the answers that wait leave at once too.

</details>

<details><summary>"Too late", but the question is still in the terminal</summary>

It happens when you wrote in the agent's terminal while its question was there: volee takes it
for answered. Nothing is lost. Answer in the terminal.

</details>

## Next

It has finished? [Read and merge its work](read-and-merge.md).
