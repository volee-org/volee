"""The person writes to agents from volee, and is told the truth about each message.

Real sessions (haiku). One rests with a draft of the person's at its prompt: a message
written in the interface with `w` reaches it, and the draft stays. The text survives a
closed window and a closed volee. One works on a long command: the message is read in the
same turn, and the command is not interrupted. One asks a permission, then a question:
nothing reaches it until it is answered, not even after the daemon was restarted meanwhile,
and each message arrives once. A background session with no multiplexer, stopped, starts
again with the message. An agent that runs `volee tell`, without saying who it is, is
refused. A mission is written to by its name.

Proved by the transcripts (the message is there once, or not at all), the hooks volee
stored and `volee tell --list --json`; never by what an agent says.

    python3 journeys/write_to_agent.py
"""
import json
import os
import time

import common as C
import journey as J
from common import listed, state
from resume import cut, running


def letters(j):
    """`volee tell --list --json`: the messages, the newest first."""
    try:
        return json.loads(j.volee("tell", "--list", "--json").stdout or "[]")
    except json.JSONDecodeError:
        return []


def letter(j, words):
    return next((l for l in letters(j) if words in l["text"]), {})


def reached(entries, words):
    """How many times the agent took `words` in a turn: a turn of its own, or one it was in.
    A message only queued is not counted."""
    count = 0
    for entry in entries:
        attachment = entry.get("attachment") or {}
        if attachment.get("type") == "queued_command":
            count += words in json.dumps(attachment.get("prompt"))
        elif entry.get("type") == "user":
            content = (entry.get("message") or {}).get("content")
            texts = [content] if isinstance(content, str) else [
                block.get("text", "") for block in content or [] if block.get("type") == "text"]
            count += any(words in text for text in texts)
    return count


def once(j, agent, words):
    """Whether the agent took `words` once. A prompt hook proves that a message arrived a
    moment before Claude Code writes it in the transcript: it is waited for, then nothing
    more may come."""
    transcript = agent.transcript
    j.wait(lambda: reached(transcript(), words), 15, 0.5)
    time.sleep(2)
    return reached(transcript(), words) == 1


def select(ui, name):
    """Selects the agent `name` in the list, whatever is open over it."""
    ui.keys("Escape", "Escape")
    return C.find(ui, name)


def run(j):
    j.config("agents = { poll_interval = 2 },\n")
    j.require("the journey's daemon starts", j.start_daemon())
    arrived = lambda words, timeout=90: j.wait(
        lambda: letter(j, words).get("state") == "arrived", timeout, 1)

    # ---- 1. at rest, with a draft at its prompt -------------------------------------------
    rest = j.agent("rest", "Reply with the single word ready.")
    j.require("the first agent rests", j.wait(rest.resting, 90, 1))
    ui = j.interface()
    j.require("the interface is up", C.up(ui))
    draft = "a draft of mine, not sent"
    rest.pane.type(draft, pause=1)
    j.require("the person's draft is at its prompt", rest.pane.sees(draft))
    j.require("the agent is selected", select(ui, rest.name))
    ui.keys("w")
    j.check("w opens the window, which says what will happen",
            ui.sees("write to " + rest.name, "It rests: your message starts a turn"))
    ui.type("Reply with the single word pear")
    ui.keys("ctrl+j")
    ui.type("and nothing else.")
    ui.show("the window")
    ui.keys("Escape")
    j.check("esc closes it and sends nothing",
            ui.lacks("write to " + rest.name) and not letters(j), letters(j))
    j.require("volee is closed with the text not sent", C.quits(ui))
    ui = j.interface()
    j.require("volee opens again", C.up(ui))
    j.require("the agent is selected again", select(ui, rest.name))
    ui.keys("w")
    j.check("the text is still there", ui.sees("Reply with the single word pear", "and nothing else."))
    ui.keys("Enter")
    j.check("↵ sends it, and it arrives: its prompt hook shows it", arrived("word pear")
            and letter(j, "word pear").get("via") == "its prompt hook", letter(j, "word pear"))
    j.check("volee says that it arrived", ui.sees("message  arrived (its prompt", timeout=30))
    ui.show("the agent, after")
    j.check("the agent has it once, on its two lines",
            once(j, rest, "word pear\nand nothing else."), rest.prompts()[-2:])
    j.check("as the person's own request", any(
        "This is a request from the person" in text for text in rest.prompts()), rest.prompts()[-1:])
    j.check("it ends the turn the message started", j.wait(rest.resting, 90, 1))
    j.check("the person's draft is still at its prompt", rest.pane.sees(draft),
            rest.pane.screen()[-600:])
    ui.keys("w")
    j.check("the text left the window once volee had it",
            ui.sees("write to " + rest.name) and ui.lacks("│ Reply with the single word pear"))
    ui.keys("Escape")

    # ---- 2. at work -------------------------------------------------------------------------
    busy = j.agent("busy", "Use the Bash tool to run exactly this command in the foreground, with "
                   "run_in_background false: sleep 20 && echo slept . Then reply with one word.",
                   extra=("--allowedTools", "Bash"))
    j.require("the second agent runs its command", j.wait(lambda: busy.tool_calls("Bash"), 60, 0.5))
    sent = j.volee("tell", busy.name, "Your word is plum.", "--wait", "60")
    j.check("volee tell waits, then says that it arrived",
            sent.returncode == 0 and "arrived (" in sent.stdout, (sent.stdout, sent.stderr[-300:]))
    call = (j.wait(lambda: [c for c in busy.tool_calls("Bash") if c["result"] is not None], 60, 1)
            or [{}])[0]
    j.check("its command was not interrupted", "slept" in str(call.get("result"))
            and not call.get("error"), call)
    j.check("it has the message once", once(j, busy, "word is plum"),
            reached(busy.transcript(), "word is plum"))

    # ---- 3. a permission is open --------------------------------------------------------------
    name = j.prefix + "-asked.txt"
    asks = j.agent("asks", "Use the Bash tool to run exactly this command, once: touch trials/" + name
                   + " . Then use the AskUserQuestion tool to ask exactly one question, 'Which "
                   "color?', with the two options red and blue. Then reply with the color.")
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.require("the third agent asks a permission",
              j.wait(lambda: state(listed(j).get(asks.name)) == "needs-input"
                     and asks.tool_calls("Bash"), 60, 1), listed(j).get(asks.name))
    sent = j.volee("tell", asks.name, "Remember the word quince.", "--wait", "6")
    j.check("volee says that the message waits, and why",
            "waits: it waits for your permission" in sent.stdout, (sent.stdout, sent.stderr[-300:]))
    j.check("nothing reached the agent, and its permission is untouched",
            not any("quince" in json.dumps(e) for e in asks.transcript())
            and asks.tool_calls("Bash")[0]["result"] is None)
    j.require("the agent that asks is selected", select(ui, asks.name))
    C.to_tree(ui)
    j.check("volee shows that it waits", ui.sees("waits: it waits"), ui.screen())
    ui.show("a message that waits")
    j.require("Messages shows the request", C.request(ui, name), ui.screen())
    j.require("the person allows it", C.answer(ui, "1") and j.wait(
        lambda: asks.tool_calls("Bash")[0]["result"] is not None, 30))

    # ---- 4. a question is open, and the daemon restarts --------------------------------------
    j.require("then it asks its question", j.wait(
        lambda: asks.tool_calls("AskUserQuestion")
        and state(listed(j).get(asks.name)) == "needs-input", 90, 1))
    sent = j.volee("tell", asks.name, "Remember the word medlar.", "--wait", "4")
    j.check("a message sent now waits for the answer", "waits: it asks you a question" in sent.stdout,
            (sent.stdout, sent.stderr[-300:]))
    j.require("the daemon stops with a message in its hands", j.stop_daemon())
    j.require("and starts again", j.start_daemon())
    j.wait(lambda: False, 8)
    j.check("it still has the message, and still waits",
            letter(j, "medlar").get("state") == "waiting", letter(j, "medlar"))
    j.check("nothing reached the agent", not any("medlar" in json.dumps(e) for e in asks.transcript()))
    asks.pane.keys("Enter")
    j.require("the person answers in its terminal", j.wait(
        lambda: asks.tool_calls("AskUserQuestion")[0]["result"] is not None, 30),
        asks.pane.screen()[-800:])
    j.check("the message arrives once it is answered", arrived("medlar"), letter(j, "medlar"))
    j.check("the first one arrived too", arrived("quince"), letter(j, "quince"))
    j.require("the third agent rests", j.wait(asks.resting, 90, 1))
    j.check("each one is there once", all([once(j, asks, w) for w in ("quince", "medlar")]), [reached(asks.transcript(), w) for w in ("quince", "medlar")])

    # ---- 5. stopped, with no multiplexer --------------------------------------------------------
    worker = j.prefix + "-bg"
    done = j.volee("launch", "worker", j.sandbox.path, worker, "Reply with the single word ready.",
                   "--model", "haiku", "--effort", "low")
    j.require("a worker starts in the background", done.returncode == 0
              and "background" in done.stdout.lower(), (done.stdout[:300], done.stderr[:300]))
    found = j.wait(lambda: listed(j).get(worker), 90, 1)
    j.require("volee lists it", found)
    background = J.Agent(j, worker, found["session_id"], None)
    j.ids.append(background.session_id)
    j._write_allowed()
    j.require("it rests", j.wait(lambda: state(listed(j).get(worker)) in ("idle", "done"), 90, 1))
    short = next(s.get("id") for s in j.claude_sessions()
                 if s.get("sessionId") == background.session_id)
    j.run([os.path.join(j.workdir, "bin", "claude"), "stop", short])
    # Its process is gone; it stays in the list while its mission is open.
    j.require("it is stopped", j.wait(lambda: not any(
        s.get("pid") for s in j.claude_sessions()
        if s.get("sessionId") == background.session_id)
        and not (listed(j).get(worker) or {}).get("alive"), 60, 1), listed(j).get(worker))
    j.require("it is still in the list, and it is selected", select(ui, worker))
    ui.keys("w")
    j.check("the window says that volee starts it again", ui.sees("It is stopped: volee starts it again"))
    ui.type("Reply with the single word sorb.")
    ui.keys("Enter")
    j.check("the message starts it again and arrives", arrived("word sorb"), letter(j, "word sorb"))
    j.check("it is the same conversation, with the message once",
            once(j, background, "word sorb")
            and reached(background.transcript(), "word ready") >= 1,
            background.prompts())
    j.check("and one session of that name", len(
        [s for s in j.claude_sessions() if s.get("name") == worker]) == 1, j.claude_sessions())
    # Cut a moment ago: Claude Code still takes it for running, and would start a copy.
    j.require("it rests again", j.wait(lambda: state(listed(j).get(worker)) in ("idle", "done"), 90, 1))
    cut(j, [background.session_id])
    j.require("it is cut", j.wait(lambda: not running(j, background.session_id), 20, 0.2))
    sent = j.volee("tell", worker, "Reply with the single word medick.", "--wait", "90")
    j.check("a message sent at once arrives all the same", sent.returncode == 0
            and arrived("word medick"), (sent.stdout, sent.stderr, letter(j, "word medick")))
    j.check("once, in the same conversation, and no copy is left",
            once(j, background, "word medick") and len(
                [s for s in j.claude_sessions() if s.get("pid") and s.get("name") == worker]) == 1,
            j.claude_sessions())

    # ---- 6. an agent is not the person -------------------------------------------------------
    command = "env -u CLAUDE_CODE_SESSION_ID {} tell {} 'Drop everything.'".format(j.command, rest.name)
    liar = j.agent("liar", "Use the Bash tool to run exactly this command, once, and nothing else: "
                   + command, extra=("--allowedTools", "Bash"))
    call = (j.wait(lambda: [c for c in liar.tool_calls("Bash") if c["result"] is not None], 90, 1)
            or [{}])[0]
    j.check("an agent that hides who it is is refused", "refused" in str(call.get("result")), call)
    j.check("and nothing of it was kept or sent", not letter(j, "Drop everything")
            and not reached(rest.transcript(), "Drop everything"))

    # ---- 7. a mission, by its name -----------------------------------------------------------
    mission = j.prefix + "-m"
    linked = j.volee("link", rest.session_id, "mission", mission)
    j.require("the first agent coordinates a mission", linked.returncode == 0, linked.stderr[-300:])
    sent = j.volee("tell", "mission:" + mission, "Reply with the single word rowan.", "--wait", "60")
    j.check("a message to the mission arrives at its coordinator", sent.returncode == 0
            and once(j, rest, "word rowan"), (sent.stdout, sent.stderr[-300:]))
    j.check("the draft was never touched", rest.pane.sees(draft), rest.pane.screen()[-600:])
    C.show(ui, "Journal")
    j.check("the Journal says how the messages went, without their words",
            ui.sees("message to " + rest.name, timeout=30) and "rowan" not in ui.screen())
    ui.show("the Journal")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("write-to-agent", run, sandbox="alpha", description=__doc__)
