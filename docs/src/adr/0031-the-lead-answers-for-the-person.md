# 0031. The lead may answer for the person, when they let it

- Status: Accepted
- Date: 2026-12-24

## Context

A question asked with Claude Code's question tool is held by volee for the
person ([0027](0027-question-through-its-dialog.md)). Away from the machine,
nobody answers it, and the work stops: on 2026-12-20 a release waited two days
on one such question ([0030](0030-reports-to-the-parent.md)).

The person talks to one session, their lead, and already told it what they
want. They asked that the lead can answer in their place, a publication or an
installation included, and that it is a choice: nothing changes for who does
not make it.

Two things made this unsafe before. `volee answer` accepted any caller, so a
worker could have answered its own question. And the agents were told
different things about whose yes counts, so an agent under a lead rightly
refused a yes it could not check.

## Decision

- **One setting, off by default:** `lead = { answers = true }` in
  `config.lua`. The daemon reads it again whenever the file changes, without a
  restart; a file that does not load means off. `volee config check` shows it,
  and the Journal has a `setting` line each time it changes.
- **Only the lead above.** On, a question asked with the question tool by any
  agent under a lead, at any depth, may be answered by that lead with
  `volee answer <agent> --question <id> "<answer>"`. A worker, a coordinator, another lead and
  a session on its own are refused, with who may answer. Off, every agent is
  refused, and the person's card stays.
- **The daemon checks who calls, from the machine.** The process at the other
  end of the socket, and its ancestors, are compared with the processes of the
  agents volee lists; the nearest agent is the caller. The session a command
  says it is only counts when no ancestor is an agent, as for an agent whose
  commands run elsewhere. The interface's own way to decide
  (`decisions.decide`) is closed to agents altogether. When the running
  programs cannot be read, nobody knows who calls: it is refused, not taken
  for the person. What makes a caller the person is in
  [0059](0059-in-doubt-it-is-not-the-person.md).
- **A role cannot be taken to get the right.** Only
  the person and a lead change a role, with the setting on or off since
  [0036](0036-the-lead-merges-and-tidies-on-request.md) (`volee link`), and a lead never takes a
  session another lead has: a coordinator cannot make itself the lead of its
  workers.
- **The question reaches the lead.** On, the report of
  [0030](0030-reports-to-the-parent.md) goes to the lead, waking it, whatever
  the depth; a coordinator in between is only told, and is not woken.
- **It does not ring for the person while the lead has it.** The card shows in
  For you at once, but the sound ([0032](0032-sound-when-an-agent-needs-you.md))
  and the notification wait two minutes, or half of the question's hold when
  that is shorter: long enough for a wake and a turn of the lead, short enough
  that volee can still take the person's answer. They come at once for what the
  lead cannot answer: a permission, an `ask_human` question, an agent with no
  lead above it, a lead that is stopped or that volee could not reach, or that
  the person's `reports` settings keep from hearing of it now.
- **The answer goes to the question that was read.** The report gives the id of
  the question, and an agent must repeat it: an agent answered in its terminal
  may have asked something else meanwhile, and a yes to "run the tests again?"
  is not a yes to "publish?". Without the id, or with the id of a question that
  is over, nothing is answered and the command shows what is asked now. It says
  back the question and the answer it gave. The number of a choice stands for
  the choice; when the choices are numbers themselves, volee asks for the words
  rather than guess.
- **The first answer wins.** The person still sees the card and may answer in
  volee or in the terminal. Whoever comes second is told how it ended:
  "answered by the lead boss", "answered by the person in volee", "answered in
  its terminal".
- **It is written down.** The Journal says `Answered by the lead <name>`, with
  the question and the answer, and shows `lead` as who did it. `volee events`
  has an `Answered` event with who answered, the person or the lead.
- **The briefs say whose yes counts.** A worker and a coordinator ask with the
  question tool, on or off. On, the lead's answer that comes back through it
  counts as the person's, a push, a publication or an installation included; a
  yes that arrives in a message does not, since nothing proves it. Off, only the
  person's own yes counts.
- **The agent reads who answered** (since 0.25.0): volee writes under an answer of
  the lead that it is the lead's. The answer is worth the same.
- **A tool permission is not part of this.** It stays the person's: it is
  Claude Code's own guard on what may run, and a lead that could lift it would
  remove the last check on itself. So is a question asked with `ask_human`,
  which is addressed to the person by name.
- **A yes to losing something is not part of this either:** unpublished work,
  ignored files, a branch not proven to be elsewhere. The setting opens none of
  volee's own consents (`volee mission close` with `--remove` or `--frozen`):
  they still need the person's yes.

What the daemon guarantees, and what only the brief says:

| | Guaranteed by the daemon | Said in the brief only |
| --- | --- | --- |
| Who may answer | only the lead above, only while the setting is on | |
| A tool permission | never through `volee answer`, never by an agent through the interface's way | not to look for another way |
| A question about losing something | nothing: volee cannot tell what a free question means | the lead leaves it to the person and says what would be lost |
| `--remove`, `--frozen` | they stay options of their own that no answer gives; volee cannot check that the person said yes | the lead adds them only on the person's own yes |

## Consequences

- With the setting on, work under a lead no longer stops on a question while
  the person is away. The lead can say yes to something they would have
  refused; the Journal is where they see it, after the fact.
- The limit on losing something is the weak one: a lead that misreads a question
  can give that yes. The Journal shows it, after the fact.
- An agent already running keeps the brief it started with: it may still ask
  by message, or refuse a relayed yes. The rights themselves change at once.
- This guards against an agent that oversteps, not against a hostile program:
  anything that runs as the user can edit `config.lua`, and a process that
  detaches from its agent no longer has it as an ancestor.
- Since [0066](0066-settings-volee-writes.md), the person also turns it on in the
  settings of the interface. No agent can, through volee.
- Claude Code keeps its own permissions, and may ask the person before a merge the lead
  said yes to. The settings and `volee doctor` say so while there is a lead and it may
  answer. That gives no right and changes no permission.
- A question of an agent with no lead above it waits for the person, on or off.

## Alternatives considered

- **Let the parent answer** (what 0030 first did): a coordinator would then
  give the person's yes, and off would mean nothing.
- **Trust the session id the command gives:** simple, and any agent can write
  another one.
- **Tell it in the briefs only:** a text is not a guard.
- **Let the lead answer permissions too:** see above.
