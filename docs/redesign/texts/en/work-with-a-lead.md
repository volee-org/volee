<!-- Page 11 of plan.md. Written for 0.30.0. Proofs in ../../home-texts/proofs.md,
     "Work with a lead", and "Is it safe?" for the table. PICTURE: a note for the design says
     which screen to show. -->

# Work with a lead

After this page you can let one agent hand out the work to others, and you know what it may do
in your place.

You need none. [The roles](roles.md) says when a lead helps, and when a coordinator or a single
agent is enough.

## Start one

1. Press `space`, `a`, `l`.
2. Give it a name, and say what you would like. You can leave that empty.
3. `↵` starts it. Its conversation opens in volee: `i` to write to it.

**Nothing to ask yet?** It then begins by looking around, and changes nothing: sessions without a
role, copies already merged, finished work nobody read. It ends by asking what to do with them.

It is an agent like the others, and it uses your quota like the others. It hands out the work
and writes no code: [what holds it to that](roles.md#the-lead).

<!-- PICTURE: the tree with a lead, two missions, their workers, one that waits.
     Recorded screen: shell_tests__tree_120x40. -->

## Ask it for something

Talk to it as you would to a person who runs a team:

> The refund total is wrong on the order page, and three links are dead in the guide. Have both
> fixed.

For each thing it opens a mission, with one agent, or several under a **coordinator** when the
goal is large. Things that do not depend on each other are done at the same time.

`↵` then `i` brings you back to it at any time. `w` writes to it without opening its conversation.

You can open the agents under it in the same way, and talk to them yourself. If you change what one
of them does, tell the lead too.

## Follow without reading everything

The tree shows who works for whom: the lead, its missions, their agents.

- **Red** still means you. A permission, and by default a question, comes to you, whoever the
  agent works for. Messages gathers them all: [answer there, or in the conversation](answer-an-agent.md).
- **The lead hears the rest.** When an agent under it ends, fails or asks, volee tells the lead,
  and wakes it if it rests. To keep the reports for its next turn, change *reports* in the
  settings (`,`).
- `+` on a mission shows its steps and what each one gave.

`M` then `tab` shows what the agents wrote to one another. You do not have to read it.

## Take the result

One mission makes one branch in each project, however many agents worked on it. You read it once
everybody has finished, and [merge it](read-and-merge.md) yourself.

You can also tell the lead: "merge the refunds mission", then "close it".

## What a lead may do in your place

| | You | A lead | Any other agent |
| --- | --- | --- | --- |
| Allow a command | Yes | No | No |
| Answer another agent's question | Yes | Only if you turn it on, and only for agents under it | No |
| Give an opinion | Yes | No | No |
| Merge | Yes | Work under it. Not if its last tests failed, nor while the checks of its pull request fail or still run. If GitHub shows volee no check, it is not refused | No |
| Change an agent's model or effort | Yes | Agents under it | No |
| Change what an agent may do without asking | Yes | No | No |
| End an agent whose work is delivered, and put its copy away | Yes | One under it | Only the coordinator of its mission |
| Close a mission | Yes | One under it, or that no other lead has | No |
| Start an agent | Yes | Yes | **Yes** |
| Start a lead | Yes | Yes | No |

**A lead is told to merge, or to close, only when you ask it to.** volee cannot check
that you did: it writes down who merged.

**Any agent can start another one**, and that spends your quota. No setting prevents it
today. A lead is told not to go over three at once without your yes; volee does not check it.

You are not held to the lead's rules: volee lets you merge when tests failed, and shows you that
they did. It does not show you the [checks of your code host](code-hosts.md). One rule holds for
both of you: a project on a code host is merged [through an open pull
request](read-and-merge.md#merge).

## Let it answer questions for you

Off at first. `,` opens the settings: *the lead answers for me*. volee asks for your `y`.

**Its yes then counts as yours**, for a publication too. It never answers a permission. You can
still answer first. When the lead says nothing for two minutes, the question calls you.

It is told to leave you any question about losing something, such as a deletion. volee cannot
check that either: a question is free text.

For one agent only, press `,` then `tab` on it: *the lead answers*, yes or no.

## Put your own sessions under it

An agent you started by hand works for nobody. Select it, press `L`, and choose this lead, or one of
its missions. [What that changes](roles.md#make-a-role-yours)

<details><summary>End a lead</summary>

`space`, `a`, `k`, like any agent. Its missions stay, and so do their agents. Start another lead
when you like, and link them to it with `L`.

</details>

## Next

[Tidy up](tidy-up.md) once a mission is over.
