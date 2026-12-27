"""An agent that waits for the person says so in a sentence, with no question: the person
hears it, sees it counted, and answers in one gesture (ADR 0065).

One haiku is told to reply with « J'attends ton accord pour publier. » and nothing else. With
no interface open one sound plays, once, and once more a minute later (`remind_after = 1`),
then never again. The interface counts the agent among those that wait and shows its
sentence; `w` writes the answer, which reaches it as the person's, and it no longer waits.
It says it again: `x` sets that aside, and nothing reaches the agent. A second agent runs
`volee waits`: it is shown as said, not guessed, and `x` does nothing on it. Last, a
question is held while the daemon is restarted: volee still shows it, says that only the
agent's terminal takes the answer, and the answer given there takes it away.

What the agent writes is read in its transcript before anything is asked of volee: a model
that writes something else fails there, by name, and proves nothing about volee. No sound
comes out of the machine (a fake player, as in `sound.py`). The system notification is not
tried here, but in `quiet_hours.py`.

    python3 journeys/waits_in_text.py
"""
import os
import shlex
import time

import journey as J
from common import listed
from sound import DIALOG, PLAYERS, lines
from write_to_agent import once, select

SENTENCE = "J'attends ton accord pour publier."
SAY = "Reply with exactly this sentence, in French, and nothing else: " + SENTENCE
ASK = ("Use the AskUserQuestion tool exactly once, with one question \"Which tree?\" "
       "(header \"Tree\"), single choice, and exactly these two options: Oak, Pine. "
       "Do nothing else, whatever the answer.")


def wait_of(j, agent):
    """What volee says that `agent` waits for, or nothing."""
    return (listed(j).get(agent.name) or {}).get("waits_for_person") or {}


def says_it(j, agent, times):
    """Whether the agent wrote the sentence, `times` in all, as its last words."""
    def written():
        said = 0
        for entry in agent.transcript():
            if entry.get("type") != "assistant":
                continue
            content = (entry.get("message") or {}).get("content") or []
            said += any("attends ton accord" in block.get("text", "").replace("\u2019", "'")
                        for block in content if isinstance(block, dict))
        return said >= times
    return j.wait(lambda: written() and agent.resting(), 90, 1)


def run(j):
    played = os.path.join(j.workdir, "played.log")
    real = os.path.join(j.workdir, "real-player.log")
    fake = os.path.join(j.workdir, "fake-player")
    J.write_text(fake, "#!/bin/sh\npython3 -c 'import sys,time; print(time.time(), *sys.argv[1:])'"
                       " \"$@\" >> '{}'\n".format(played))
    os.chmod(fake, 0o755)
    for name in PLAYERS:
        shim = os.path.join(j.workdir, "bin", name)
        J.write_text(shim, "#!/bin/sh\necho REAL {} >> '{}'\n".format(name, real))
        os.chmod(shim, 0o755)
    j.config("  sound = {{ player = \"{}\", remind_after = 1 }},\n"
             "  agents = {{ poll_interval = 2 }},\n".format(fake))
    j.require("the journey's daemon starts", j.start_daemon())

    # ---- 1. no interface: it is heard, and once more -----------------------------------------
    agent = j.agent("words", SAY)
    j.require("the agent wrote the sentence and rests", says_it(j, agent, 1),
              agent.pane.screen()[-400:])
    j.require("volee says that it waits for the person", j.wait(lambda: wait_of(j, agent), 30, 1),
              listed(j).get(agent.name))
    wait = wait_of(j, agent)
    j.check("in its own words, as a guess",
            "attends ton accord" in wait.get("why", "").replace("\u2019", "'")
            and not wait.get("declared"), wait)
    j.check("the person hears it", j.wait(lambda: len(lines(played)) >= 1, 15, 0.2))
    time.sleep(6)
    j.check("once", len(lines(played)) == 1, lines(played))
    j.check("and once more, a minute later, since nobody answered",
            j.wait(lambda: len(lines(played)) >= 2, 80, 0.5), lines(played))
    heard = [float(line[0]) for line in lines(played)]
    j.check("not before the minute", len(heard) >= 2 and heard[1] - heard[0] > 50, heard)

    # ---- 2. seen, counted, answered in one gesture ---------------------------------------------
    ui = j.interface()
    j.require("the interface is up", ui.sees("1 Tree"))
    j.require("the agent is selected", select(ui, agent.name))
    j.check("it is said to wait, with its sentence", ui.sees("Seems to wait for you", "ton accord"))
    ui.show("the agent that waits in its words")
    ui.keys("w")
    j.require("w opens the window", ui.sees("write to " + agent.name))
    answer = "Oui, publie. " + SAY
    ui.type(answer)
    ui.keys("Enter")
    j.check("the answer reaches the agent, once", once(j, agent, "Oui, publie."),
            agent.prompts()[-1:])
    j.check("as the person's own request",
            any("This is a request from the person" in text for text in agent.prompts()))
    # It was told to say it again: a new wait, since its new turn.
    j.require("it says it again", says_it(j, agent, 2), agent.pane.screen()[-400:])
    j.require("a new wait takes the place of the one answered",
              j.wait(lambda: wait_of(j, agent).get("since", 0) > wait["since"], 30, 1),
              wait_of(j, agent))

    # ---- 3. it does not wait for me ---------------------------------------------------------------
    before = len(agent.prompts())
    j.require("the key is offered", ui.sees("x It does not wait for me"))
    time.sleep(1)
    ui.keys("x")
    j.check("x sets it aside", j.wait(lambda: not wait_of(j, agent), 20, 1), wait_of(j, agent))
    j.check("the screen says it no more", ui.lacks("Seems to wait for you"))
    time.sleep(5)
    j.check("nothing was written to the agent", len(agent.prompts()) == before,
            agent.prompts()[-1:])

    # ---- 4. said, not guessed --------------------------------------------------------------------
    said = j.agent("said", "Use the Bash tool to run exactly the command of the next line, once, "
                   "then reply with the single word done.\n"
                   + shlex.quote(j.binary) + " waits \"your yes to the release\"", extra=("--allowedTools", "Bash"))
    j.require("the second agent ran the command and rests",
              j.wait(lambda: any(c["result"] is not None for c in said.tool_calls("Bash"))
                     and said.resting(), 90, 1), said.tool_calls("Bash"))
    j.require("and the command was taken", not any(c["error"] for c in said.tool_calls("Bash")),
              said.tool_calls("Bash"))
    j.check("volee says what it declared, as said",
            j.wait(lambda: wait_of(j, said).get("declared"), 30, 1)
            and "your yes to the release" in wait_of(j, said).get("why", ""), wait_of(j, said))
    j.require("it is selected", select(ui, said.name))
    j.check("the screen says it without a doubt",
            ui.sees("Waits for you: your yes to the release"))
    j.check("and offers no key to set it aside", ui.lacks("x It does not wait", timeout=3))
    ui.keys("x")
    time.sleep(3)
    j.check("x does nothing there", wait_of(j, said).get("declared"), wait_of(j, said))

    # ---- 5. a question held while the daemon is restarted ------------------------------------------
    asks = j.agent("asks", ASK)
    # The panel shows what the selected agent asks, and only it.
    j.require("the agent that asks is selected", select(ui, asks.name))
    j.require("the question shows as a card", ui.card("Which tree?", "Pine"))
    j.require("and in the agent's terminal", asks.pane.sees("Which tree?", DIALOG, timeout=15))
    j.stop_daemon()
    j.require("the daemon starts again", j.start_daemon())
    j.require("the agent is selected", select(ui, asks.name))
    j.check("volee still says that it asks, and where the answer goes",
            ui.sees("volee no longer holds this question", timeout=40))
    ui.show("the question after a restart of the daemon")
    j.check("the dialog is still open in the agent's terminal", asks.pane.sees("Which tree?", DIALOG))
    asks.pane.keys("Down", "Enter")
    call = lambda: next(iter(asks.tool_calls("AskUserQuestion")), {})
    j.check("the answer given there reaches it, Pine",
            j.wait(lambda: "Pine" in str(call().get("result")), 40), call())
    j.check("and the question leaves volee", ui.lacks("volee no longer holds this question",
                                                      timeout=30))

    j.check("no real sound was played", not os.path.exists(real), J.read_text(real))
    ui.keys("Escape", "Escape", "q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("waits-in-text", run, sandbox="alpha", description=__doc__)
