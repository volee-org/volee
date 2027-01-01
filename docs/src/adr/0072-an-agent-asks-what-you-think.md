# 0072. An agent can ask what you think, and go on

- Status: Accepted. Amends [0065](0065-an-agent-never-waits-in-silence.md) (a third thing an
  agent can say), [0069](0069-messages-is-a-box-and-a-story.md) and
  [0071](0071-the-tree-is-the-only-screen.md) (one more section, one more mark) and
  [0032](0032-sound-when-an-agent-needs-you.md) (one more kind of call). Builds on
  [0051](0051-writing-to-an-agent.md) for the way an answer travels.
- Date: 2026-12-28

## Context

A lead showed the person a mock-up and ended with "tell me what you want to change, nothing is
blocked". It then went on with something else. The person saw nothing in the tree: no wait, no
question, nothing to read. They noticed by chance that somebody hoped for a word from them.

volee knew two things to show. An agent that waits is stopped until it is answered. Work that is
finished is to be read. Between the two there was nothing, so an agent had to choose between
stopping for an opinion it could do without, and asking for it in a sentence that nobody sees.

Reading the words better (ADR 0065) would not have found it. The turn had been started by another
agent, where volee reads almost nothing on purpose, and the sentence itself said that nothing was
blocked.

## Decision

1. **An agent declares that it would like the person's opinion**, and goes on. It is never guessed.

   ```sh
   volee feedback "The home page is ready to try. Do you like it?" \
     --look https://example.org/home --answer "Keep it" --answer "Too busy" --about home-page
   volee feedback --over --about home-page
   ```

   Any agent has the same thing over MCP, as `ask_feedback` and `withdraw_feedback`. The command
   returns at once and says that the answer will come as a message. It is for an agent volee lists,
   whose name volee reads from the process: another one could not receive the answer, and is sent to
   the MCP server.
2. **It says something short, and shows something.** A text of 400 characters at most; one
   address, `http` or `https` with no user part, or one file that exists; no answer, or from two
   to six. volee invents no answer: with none offered, the person writes or sets it aside.
3. **It is a mark beside the state, never a state.** The agent may work, rest, or even wait for
   the answer to a question at the same time. The mark is `◐`, in yellow, on the card, in the rail,
   in the list, on the top line and in Messages, with its own filter. Red stays for what is
   stopped.
4. **It comes after what is blocked and before what is to read**, everywhere volee sorts. `n`
   goes there only once nobody is blocked. A mission with one is never reduced (ADR 0071).
5. **It stops nothing.** An agent with one open is not waiting for the person: its next action is
   given, its reminder is sent, its mission can be closed, and closing says what is left without
   an answer. Only `volee release` refuses to end a worker that has one open, its session ended or
   not: the answer would start it again.
6. **The person answers as they answer a question**, with a choice or their own words, and has
   the same five seconds to take it back. The answer goes to the agent as a letter of the person
   (ADR 0051), stored first, proven, with what had been asked and shown. An agent that rests
   starts again on it. An agent that has no session in volee reads it with `read_answers`. It goes
   one way only: one that went as a letter is never given by `read_answers`. When the letter cannot
   leave, it is refused with why, and the demand stays. When it does not arrive, the demand comes
   back with why, and with the answer to send again, as a question does (ADR 0065).
7. **It ends** when:
   - the person answers it in volee;
   - the person writes to that agent, in volee or in its terminal. The agent is told, with that same
     message, which demand it is taken for (its last one), and to ask again if it was about something
     else. A command (`/clear`, `/compact`) is not an answer, nor is what answers another thing:
     another opinion, a question it waits on, a request to fix finished work. **Nor is what the
     person did not send** (amended in 0.34.0, after a defect of 0.33.0: the report of a subagent
     handed back to the session was taken as the person's answer, and closed an opinion they had
     not seen). A session receives as a prompt everything Claude Code and volee deliver to it, and
     one function says who sent each (`crate::spoken::read`), for the opinions, the waits (ADR
     0065), the description of a task and the notes of a lead. It has four answers. *An agent*:
     `<cross-session-message>` (another session; one whose attributes cannot be read included),
     every `<agent-message>` (the report of a subagent, handed back), anything after `Another
     Claude session`. *A machine*:
     `<task-notification>`, `<system-reminder>`, `<user-prompt-submit-hook>`, the families
     `<command-...>`, `<local-command-...>` and `<bash-...>`, `[SYSTEM NOTIFICATION - NOT USER
     INPUT]`, `[Cross-session idle notice]`, `[Cross-session delivery notice]`, and the words of
     volee (`From volee`, or signed by it). *Not known*: a text that starts with any other tag
     (the person may have typed `<div> is broken`), and a request that says volee relayed it for
     the person without the proof of it. *The person*: the rest. **Only the person ends
     something**; what is not known ends nothing and answers nothing, and its words are kept for
     a description. What does not show before a frame (a byte order mark, zero-width characters,
     the mark of a picture) hides it from nobody.
     **A relayed request is the person's only when the daemon proves it**, by its id and its
     words together. The sentence volee writes above it proves nothing, since another session can
     write it; neither does the id, which the session that received it can read. What was
     delivered must be, from its first character (after the one line Claude Code may write before
     it, or inside its envelope with no name), exactly what volee writes for a message of the
     person, and its words must be those the daemon stored under that id (ADR 0051) for that very
     session, or for a session it is proven to go on from (the steps of ADR 0063, and nothing
     weaker). The sentence in the middle of other words is never proven. A message that still
     waits to be handed over proves as well as one that arrived: the person wrote it. The same
     message delivered twice says nothing they did not say, and is theirs both times. The proof
     is judged when the prompt is taken: a message volee forgot before that, as old, proves
     nothing, and the words are then nobody's.
     A message the person sent with a paste in it is theirs and is an answer, even with no typed
     word; only what they typed is read as their own words. A command with words after it
     (`/review the diff`) is a request, and still no answer to an opinion. It does start the
     agent's turn, so, as a command alone always did, it ends a wait (ADR 0065).
     The words of an agent are kept without the frame around them, Claude Code's or volee's; a
     text nobody is known to have written may still say what an agent is for, and is then said
     to be of an unknown writer, never a task somebody gave.
     What volee adds after the person's words in such a message ("Not the person's words, but
     volee's: ...") is known by its first words and not compared with what volee wrote: it is
     never read as the person's. The search by the id reads the stored messages without an index,
     and only for a prompt that makes the claim.
     This is not a permission: no yes and no right depends on "the person spoke". A session
     that writes on the raw socket of another, past Claude Code, is outside what volee reads.
     **The limit**: volee knows the frames it lists. A text with no frame is read as the
     person's, because the hook gives nothing else to tell a typed line from a line a program
     delivered bare; so is a paste Claude Code does not mark. A frame added later is "not known"
     when it starts with a tag, and read as the person's when it starts with plain words, until
     it is listed: in `MACHINE_TAGS`, `AGENT_TAGS` or `BRACKETS` of `spoken.rs`, with its real
     first line in the test `no_frame_of_claude_code_or_of_volee_is_the_person`. A message sent from
     volee closes it when it arrives, not when it is sent. In between the demand leaves the list, and
     it comes back, with why, when the message does not arrive;
   - the person sets it aside (`x`): nothing is sent;
   - the agent withdraws it, or asks again **on the same subject**, which replaces it. An answer
     written for the old one is refused and shown again
     ([0057](0057-a-yes-answers-what-was-read.md));
   - its mission is closed.

   It does not end with the session, and follows the agent into another one
   ([0063](0063-an-agent-keeps-its-role-in-a-new-session.md)). An agent has three subjects open at
   most; the fourth is refused and names them.
8. **An opinion is not a permission.** What an agent may not do without a yes (a push, a release, a
   deletion, a cost) is asked with the question tool. The command says so in its help, and the answer
   carries the sentence. Only the person answers: a lead that answers questions in their place
   ([0031](0031-the-lead-answers-for-the-person.md)) does not have their taste.
9. **It is called once at most, and by default not at all.** It is one more kind among the sounds, off
   like finished work, with no reminder, nothing at the end of the quiet hours and no system
   notification. Asked again on the same subject, it does not call again.
10. **The launch briefs say when**: what you cannot go on without, ask with the question tool; what
    you show, hoping for a word while you go on, with `volee feedback`. An agent under another one
    still reports to it, and uses this only for what the person should see for themselves.
    `volee ls` says it beside the state, and its JSON gives the subject without the text: what a
    command prints goes to files and to other programs.
11. **It is a question that does not block.** It is kept in the table of `ask_human`, with whether it
    blocks, what it shows, its subject, its session and how it ended. The state given to the
    interfaces has it in a list of its own, not among the decisions: an older interface shows nothing
    rather than a false wait.
12. **What it shows is opened by the person, never by volee on its own.** `e` gives an address to the
    browser, after the checks of [0048](0048-volee-selects-text-itself.md), and a file to the editor.
    Only pages, pictures and PDF files go to the program of the system, as one argument, with no shell.

## Consequences

- The sentence "tell me what you think" has a place, and the person can empty it.
- An agent can ask too often. The limit of three, the replacement by subject and the silence keep
  the cost low; there is no other guard.
- A message about something else closes the demand by mistake. The agent knows it at once and can
  ask again: better than a mark that stays after the person has answered in the terminal.
- An agent of another AI has no card: its demand is in the box and on the top line only.
- A guess of ADR 0065 made in the turn of a demand is dropped: the agent has said what it wanted.
  It stays dropped once the person sets the opinion aside. What the agent declared with
  `volee waits` is a wait all the same.

## Alternatives considered

- **Guess better.** The words that ask for an opinion are those of any polite report. It would call
  for nothing, often.
- **`volee waits` with a flag.** Everything that reads a wait takes the agent for stopped: the
  reminders, the next action, the release, the red. Each would need the exception.
- **The question tool with a time limit.** It stops the agent for that time, and an answer given
  later is lost.
- **A finished work with a note.** Nothing is finished, and there may be no commit at all.
