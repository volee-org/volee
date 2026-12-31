# 0063. An agent keeps its role when its conversation has a new session

- Status: Accepted. Lifts a known limit of
  [0019](0019-closing-a-mission.md) and [0030](0030-reports-to-the-parent.md). Amended in
  0.33.0 (point 8): the name of an agent means the session it went on in.
- Date: 2026-12-27

## Context

volee knows an agent by the id of its session. Claude Code gives the same agent
another one when the person types `/clear`, or moves the conversation to the background
with the left arrow. The role, the mission, the workers, the reports and the messages
stayed with the first id. At the next report volee started the *old* conversation
again: two coordinators of the same work, and the one the person looked at received
nothing.

### What was measured

On Claude Code 2.1.358, on 2026-12-27, with an account and a daemon of their own.

- **`/clear`** sends `SessionEnd` for the old id with the reason `clear`, then
  `SessionStart` for a new id with the source `clear`, within the same second and from
  the same process. `claude agents` replaces one id by the other, with the same process
  and the same start.
- **Several in a row** do the same each time.
- **During a turn** it waits: the turn ends (`Stop`), then come the two hooks.
- **`/resume <id>`** in a session sends the same pair with `resume`, from the same
  process, and the session that starts has its old id.
- **The left arrow** on an empty prompt sends no `SessionEnd`. A new id starts with the
  source `fork`, in **another** process, which inherits the variables of the terminal.
  The first process goes on, on the list of the agents, and its session is listed no
  more. The new process is `claude --session-id <new> --fork-session --resume <path>`, or
  one that Claude Code had ready (`claude bg-spare`), whose command names no session. That
  second case was seen each time a spare program was there: the usual one for somebody who
  uses the background.
- **The first hook of such a copy** says how long ago the last answer of the conversation
  was, in whole seconds: `seconds_since_last_response`. Twice, it was 63 ms and 217 ms from
  the end of the last turn (15 s and 165 s before). The field is
  [documented](https://code.claude.com/docs/en/hooks) for a start by `resume` or `fork`,
  when the transcript has an answer, from Claude Code 2.1.251 on.
- **At that same moment a spare session starts**, for later. It has the same inherited
  variables and is never listed.
- **The transcript** of the new session has, in its first lines, `derived-from` with the
  old id, `via` `clear` or `fork`. After `/clear` it is there within seconds; after the
  left arrow, only once something was said there.
- **`/clear` inside a background session** changes its id, not the short id that
  `claude attach` and `claude stop` take: that one is no longer the start of the other.
- **The terminal an agent left** says the end of the old session when the person closes it:
  a `SessionEnd` with the reason `other`, 18 seconds after the left arrow.

### What was deduced, or not seen

- That the path of the forked process ends with `<old id>.jsonl`: the line was read cut.
  When it does not, the link waits for the transcript.
- What `/branch` does was not measured. It is taken for a copy, as below.

## Decision

1. **One function makes the step**, `follow::go_on`, given the two session ids. It writes
   the step down first (`went_on`, migration 15), then moves to the new session: the
   launch record, those of the workers under it and who asked for each action, the role
   linked by the person, the reports and what is known of their delivery, the messages
   not handed over yet, the colours, the description, and what waits for the person. A
   second call changes nothing, and a daemon that dies halfway finishes at its next look.
2. **The old session is never started again by volee**: a report, a message, a fix
   request, an action and `volee resume` all go to the new one or are refused. It is not
   listed either, once it ended.
3. **Only what is proven makes a step, and Claude Code's listing confirms it.** Any
   program of the person can send the daemon a hook. So nothing moves until
   `claude agents` lists the new session, in the very process the hooks or the transcript
   say, and the old one no more. An agent volee launched never takes the place of another.
   - `/clear`: the two hooks, of the same process, less than a minute apart, in any
     order, the first one of the new session being that start. When the daemon was down,
     the transcript of the listed session, as many steps back as there are, as long as
     what the hooks said of each does not contradict it. A transcript may name several
     conversations: after two `/clear` in a row the nearest is the first, in a copy of a copy
     it is the last. So the order is not used: the nearest is the one that none of the others
     comes from.
   - The left arrow: the `fork` in the transcript or in the command of the process,
     **and** the first session is listed no more, never said that it ended, and its
     process still runs. That is what tells it from a copy the person makes on purpose,
     which is another agent.
     When the program was ready before, neither says it until something is said there. Then
     the time of the last answer does, when the first hook gives it, from the listed process:
     the one session volee knows that was in the same folder, is listed no more, said no end,
     runs in another process, and whose last turn ended within three seconds of that time. A
     turn the person cut has no such time. When two fit, or the field is missing or is no
     whole number, nothing moves.
     The person may have copies of their own of that conversation. Of several that may be the
     one, none is: it is a doubt. A copy that began before the last words of the first
     session, or that was listed beside it for ten seconds, is not where it went; one that began
     while no daemon ran, says nothing and was not there before, leaves without a proof those
     that only the time of an answer tells. A single one is
     believed five seconds after the first session is listed no more, when the others would be
     listed too, or at once when it began after that. The word of the person goes before all of
     it, when they said it since the agent went away: a second lead they named is another lead.
     An end that the first session said once it was listed no more, or when a copy of it that
     it was never listed beside had begun, is that of the terminal it left: it counts for
     nothing, and proves as well as a program that runs. When it was cut within ten seconds of
     the start of a copy and the listings do not tell, it is a doubt; and so it is when the
     daemon started since and never saw the first session listed. For five seconds after such
     an end nothing starts the session again, whatever is listed.
   - `/resume`: only back to an earlier conversation of the *same* agent. The role goes
     back with it. The same when that one is opened elsewhere, once the last one is gone:
     it said so, or its process ended, and no copy that may be it is listed.
     While both run, the last one keeps the role. Any other conversation opened that way
     takes nothing.
4. **In doubt, nobody is started.** When the program of a session still runs and the
   session is not listed, or a copy of it runs and nobody can tell which was meant, volee
   treats it as one the person ended: the reports wait, visible, and only the person
   starts it again. The variables of the terminal and the name of a session prove nothing.
   Meanwhile its mission is not closed and it is not released: it would run on alone. The
   refusal names the session to look at, or the terminal. `volee resume` says the same
   reason, and lets the person decide. A message of theirs waits, with that reason and its
   text kept, and a fix request is refused: either would start the first session again. A fix request
   is judged on the agent the screen shows, once the screen knows what was listed last.
   **The person settles it with `volee link`.** To the very role and mission of the agent, it
   is the same agent: the step is made as if it were proven, and its goal and its lead stay
   when the link does not name others. `alone`, or another role or mission, says that it is
   another one, and the first is an agent that stopped, as any other. The refusal gives both
   commands. When nobody can tell which session it is, only a coordinator can be named that
   way, since a mission has one.
   A doubt about an agent with a role is said in For you, once, fifteen seconds after it is
   listed no more, with the session it may be, the last that began of several, and those
   commands. It lasts as long as such a copy is listed, even once the person closed the first
   terminal: started again, the agent would run beside itself. `x` sets it aside, and the rest still waits.
   The end by a `/clear` alone is a doubt too, after ten seconds, while the program runs: the
   daemon was down when the new session began.
   Before there is a doubt, in the seconds a step takes, nothing is handed to a session
   that Claude Code stopped listing while its program runs, and the work of its mission is
   not finished while another session works in its folder. When the programs cannot be read,
   nothing is handed to it for thirty seconds, no more: a broken `ps` never keeps a session
   from starting for good.
5. **A cleared conversation is told what it is.** It remembers nothing, so its first hook
   once it is listed brings the notice of its role, its mission and its lead: its first
   request, as a rule. After the left arrow it still knows. The notice names the action it
   had in progress too, with the command that says its result. Until the new session ended a
   turn of its own, its rest is no silence ([0061](0061-all-work-is-a-mission.md)): the action
   stays in progress, and the next one does not start. When nobody writes to it for a minute,
   the agent above is told once: the person cleared it, that action is still in progress, and
   a message to it goes on with it. A first turn that the person cut is a silence, as any cut
   turn.
6. **An agent that was linked counts as what it was linked to**, for `volee deliver`,
   `volee release` and `volee done` too, whatever it was launched for. Its place is the
   worktree it works in, when that is one of a repository where the mission has a branch.
   Only a recorded link counts, never what the caller says. A session the person opened
   themselves and linked to a mission delivers and says what it did as well, naming the
   action, since volee gave it none. `volee release` refuses it: only the person ends it.
7. **What it started before is its own.** A program carries the session of the moment it
   was started in. Closing a mission and releasing a worker know the earlier sessions of
   each agent, those of proven steps only, and ask for the same proofs before any signal.
   The terminal left by the left arrow is not ended: the refusal names its process, and the
   person quits it.
8. **Its name means the session it went on in** (0.33.0). The session an agent left is
   still listed, with the same name: `volee tell <name>` and every command that takes a name
   found two sessions and refused to choose, though point 1 says where its messages go. Of
   several listed sessions a name means, those another of them has the work of, by a proven
   step, are left out (`volee_proto::mission::agents_named`, on `UiAgent.earlier`). An id, or
   the start of one, still means its own session. Two sessions of one name that no step ties
   stay a doubt: both are named and nobody chooses, as point 4 says, and so does a copy that
   still runs, which is an agent of its own meanwhile.

## Consequences

- A report on its way when the person clears is said by the old session or by the new one,
  never by both. One the old conversation had read is not said again.
- A turn that ended right before the person went on is reported all the same, once: only the
  session before knows of it. Once the new one works, its own turns are the ones to tell.
- What the old conversation had been told and not written down is lost, as `/clear` means.
- A session without a role in volee is not followed through the left arrow: the background
  command it started goes on, but is no longer shown (measured with Claude Code 2.1.358).
- After the left arrow, and until something is said there, the link rests on the command
  line of a process or on a field of a hook. If Claude Code changes them, the reports wait
  until the first message or the word of the person, and then go to the new session.
- Known, and left for later: a turn cut by Escape right before a `/clear` may be reported
  twice.
- A person who copies an agent by hand and quits it within ten seconds may see the copy get
  its role, when everything fits: they went on in it.
- An agent killed in the middle of a turn is held by a copy of something else in its folder in
  which nothing was said, until that one speaks, ends or is linked. The card names it.
- A daemon that was down during the left arrow, and starts once the first terminal is
  closed, cannot tell it from a copy: the reports wait for the person.
- An agent of another AI is followed only when its hooks say the same pair with its
  process. volee does not read their transcripts: otherwise it keeps the old session, as
  before.
- volee's own change of the settings of an agent, which makes a copy, uses the same
  function. It knows whose copy it started: the session that has the work by then gives
  it, whichever of the earlier ones is named.
- For the second or two between `/clear` and the listing, a message for that agent waits.
- A conversation that the person says is another one (`alone`), in the program an agent of a
  mission was started in, keeps that mission open while the program runs: its command still
  names the agent, as that of one just started does. The refusal gives the two ways out: end
  that program, or link the agent `alone` as well.
- A step is written only when volee keeps something for the session: a launch, a role, a
  message, its colours, its description. Each row names the session that has the work now,
  and goes with the history of the hooks once Claude Code no longer has that transcript.
- When the person ends a worker themselves (`X`), a program it started before a `/clear` is
  not known as its own: it keeps the worktree there, and the person ends it. Nothing is
  lost. Closing the mission does know it.
- The confirmation is not a wall against a hostile program of the same user, which can
  write in volee's files anyway. It is one against an agent that says something wrong.

## Alternatives considered

- **Follow the variable `VOLEE_LAUNCH`, or the name:** the spare session and every copy
  have both.
- **Follow the process alone:** `/resume` opens any conversation in it.
- **Ask the person at each step:** they just did it, in front of them.
- **An id of volee's own for each agent:** clean, but every record, message and client
  names sessions today.
