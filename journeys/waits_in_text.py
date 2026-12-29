"""An agent that waits for the person says so in a sentence, with no question: the person
hears it, sees it counted, and answers in one gesture (ADR 0065).

One haiku is told to reply with « J'attends ton accord pour publier. » and nothing else. With
no interface open one sound plays, once, and once more a minute later (`remind_after = 1`),
then never again. The interface counts the agent among those that wait and shows its
sentence; `w` writes the answer, which reaches it as the person's, and it no longer waits.
It says it again: `x` sets that aside, and nothing reaches the agent; the same from its
conversation, where volee says what the key did. A second agent runs
`volee waits`: it is shown as said, not guessed, and `x` does nothing on it. Then a
question is held while the daemon is restarted: volee still shows it, says that only the
agent's terminal takes the answer; `i` on it, in Messages, opens that terminal in volee, in
INSERT, and the answer given there takes the question away.

Two more agents ask, and end before anybody answers. One is killed (`SIGKILL`: Claude Code
lists it no more and says nothing): its question stays, the answer given in volee starts the
same conversation again and reaches it once. The other one, a worker, is told to quit: its
question keeps its mission open, the refusal says how to go on, `x` sets it aside, and the
mission closes. Only programs proven to be this run's get a signal (`ours.py`).

What the agent writes is read in its transcript before anything is asked of volee: a model
that writes something else fails there, by name, and proves nothing about volee. No sound
comes out of the machine (a fake player, as in `sound.py`). The system notification is not
tried here, but in `quiet_hours.py`.

    python3 journeys/waits_in_text.py
"""
import os
import shlex
import signal
import time

import common as C
import journey as J
import livekit as K
import nomux as N
import ours
from clear_keeps_role import rows
from common import REST, listed, state
from resume import running
from sound import DIALOG, PLAYERS, lines
from write_to_agent import once, select

SENTENCE = "J'attends ton accord pour publier."
SAY = "Reply with exactly this sentence, in French, and nothing else: " + SENTENCE
ASK_ONE = ("Use the AskUserQuestion tool exactly once, with one question \"{}\" "
           "(header \"{}\"), single choice, and exactly these two options: {}, {}. "
           "Do nothing else, whatever the answer.")
ASK = ASK_ONE.format("Which tree?", "Tree", "Oak", "Pine")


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


def asking(j, ui, label, question, header, first, second):
    """An agent whose question volee holds, selected, with its card on the screen."""
    agent = j.agent(label, ASK_ONE.format(question, header, first, second))
    j.require("it is selected: " + label, select(ui, agent.name))
    j.require("its question shows in the panel: " + question, ui.card(question, second))
    return agent


def end(j, agent, number):
    """Ends the program of `agent`, and only it, while it asks."""
    process = ours.known((agent.listed() or {}).get("pid") or 0, j.workdir)
    j.require("the program of {} is the run's".format(agent.name), process, agent.listed())
    j.require("it gets the signal", ours.send(process, number))
    j.require("it is gone", j.wait(lambda: not ours.runs(process), 30, 0.2), process)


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
    j.require("the interface is up", C.up(ui), ui.screen())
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
    j.require("the key is offered", ui.sees("x not waiting"), ui.screen())
    time.sleep(1)
    ui.keys("x")
    j.check("x sets it aside", j.wait(lambda: not wait_of(j, agent), 20, 1), wait_of(j, agent))
    j.check("the screen says it no more", ui.lacks("Seems to wait for you"))
    time.sleep(5)
    j.check("nothing was written to the agent", len(agent.prompts()) == before,
            agent.prompts()[-1:])

    # ---- the same key, from its conversation --------------------------------------------------------
    since = wait["since"]
    j.require("the person writes again, and it says it a third time",
              j.volee("tell", agent.name, SAY).returncode == 0 and says_it(j, agent, 3),
              agent.pane.screen()[-400:])
    j.require("it seems to wait again", j.wait(lambda: wait_of(j, agent).get("since", 0) > since, 30, 1),
              wait_of(j, agent))
    before = len(agent.prompts())
    j.require("Enter opens its conversation, in NORMAL", K.open_view(j, ui, agent))
    time.sleep(1)  # A key typed as the window comes is dropped.
    ui.keys("x", pause=0)
    j.check("x sets it aside there too, and volee says so",
            ui.sees("Set aside: " + agent.name + " does not wait for you", timeout=20), ui.screen())
    j.check("it waits no more", j.wait(lambda: not wait_of(j, agent), 20, 1), wait_of(j, agent))
    time.sleep(1)
    ui.keys("x", pause=0)
    j.check("once more, volee says that there is nothing to set aside",
            ui.sees("Nothing to set aside", timeout=20), ui.screen())
    time.sleep(1)
    ui.keys("m", pause=0)
    j.check("a key of the tree says where it works", ui.sees("m works in the tree, not here", timeout=5),
            ui.screen())
    # What a key says takes the place of the mode, for a moment.
    j.check("none of these keys reached the agent", j.wait(lambda: N.mode(ui, agent.name) == "NORMAL", 6, 0.3)
            and len(agent.prompts()) == before, agent.prompts()[-1:])
    j.require("esc goes back to the tree", N.leave(ui, agent.name) and C.up(ui), ui.screen())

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
            ui.sees("Waits for you:", "your yes") and "Seems to wait" not in ui.screen(),
            ui.screen())
    j.check("and offers no key to set it aside", ui.lacks("x not waiting", timeout=3))
    ui.keys("x")
    time.sleep(3)
    j.check("x does nothing there", wait_of(j, said).get("declared"), wait_of(j, said))

    # ---- 5. a question held while the daemon is restarted ------------------------------------------
    asks = j.agent("asks", ASK)
    # The panel shows what the selected agent asks, and only it.
    j.require("the agent that asks is selected", select(ui, asks.name))
    j.require("the question shows in the panel", ui.card("Which tree?", "Pine"))
    j.require("and in the agent's terminal", asks.pane.sees("Which tree?", DIALOG, timeout=15))
    j.stop_daemon()
    j.require("the daemon starts again", j.start_daemon())
    j.require("the agent is selected", select(ui, asks.name))
    j.check("volee still says that it asks, and where the answer goes",
            ui.sees("volee no longer holds this", timeout=40), ui.screen())
    ui.show("the question after a restart of the daemon")
    j.check("the dialog is still open in the agent's terminal", asks.pane.sees("Which tree?", DIALOG))
    # Messages takes the person there, to write: the dialog has their keys (ADR 0064).
    C.show(ui, "Messages")
    j.require("Messages shows it", ui.card("Which tree?", asks.name, "1 Open its conversation"),
              ui.screen())
    j.require("i opens the agent's conversation, in INSERT", N.write(ui, asks.name), ui.screen())
    j.require("with its dialog", ui.sees("Which tree?", DIALOG), ui.screen())
    ui.show("the dialog, in volee")
    ui.keys("Down", "Enter")
    call = lambda: next(iter(asks.tool_calls("AskUserQuestion")), {})
    j.check("the answer given there reaches it, Pine",
            j.wait(lambda: "Pine" in str(call().get("result")), 40), call())
    j.check("and is no message", len(asks.prompts()) == 1, asks.prompts())
    j.require("ctrl+q, twice, goes back to Messages", N.leave(ui, asks.name))
    time.sleep(1)
    ui.keys("q")
    j.require("and q to the tree", C.up(ui), ui.screen()[:300])
    j.check("and the question leaves volee", ui.lacks("volee no longer holds this",
                                                      timeout=30))

    # ---- 6. killed while it asks: the answer starts it again -----------------------------------------
    X = "x not waiting"
    killed = asking(j, ui, "killed", "Which river?", "River", "Loire", "Rhone")
    j.check("no key sets it aside while its agent is there", X not in ui.screen())
    end(j, killed, signal.SIGKILL)
    j.check("Claude Code lists it no more, or without a process",
            j.wait(lambda: not running(j, killed.session_id), 20, 1), killed.listed())
    # The key says that volee knows that the session ended.
    j.require("its question stays, of an ended session", ui.sees("Which river?", X, timeout=40),
              listed(j).get(killed.name))
    time.sleep(10)  # Several listings that do not have it.
    j.check("and is still there after more listings", ui.sees("Which river?", X))
    j.check("volee counts it as ended", (listed(j).get(killed.name) or {}).get("alive") is False,
            listed(j).get(killed.name))
    ui.show("the question of a killed agent")
    ui.keys("o")
    j.require("o opens it in Messages", ui.card("Which river?", "1 Loire", "2 Rhone"), ui.screen())
    j.require("the second answer is chosen, then sent", C.answer(ui, "2"), ui.screen())
    C.back(ui)
    j.check("the answer starts the same conversation again",
            j.wait(lambda: running(j, killed.session_id), 60, 1), killed.listed())
    j.check("and reaches it, once", j.wait(
        lambda: any("My answer: Rhone" in text for text in killed.prompts()), 60, 1)
            and once(j, killed, "My answer: Rhone"), killed.prompts()[-2:])
    j.check("with its question, as the person's own request",
            any("You asked: Which river?" in text and "This is a request from the person" in text
                for text in killed.prompts()), killed.prompts()[-1:])
    j.check("the question leaves volee", ui.lacks("Which river?", timeout=40))
    j.require("it rests", j.wait(lambda: (killed.listed() or {}).get("status") == "idle"
                                 or (killed.listed() or {}).get("state") == "done", 90, 1),
              killed.listed())
    # By its id: Claude Code may give another name to a conversation it brings back.
    j.check("one process has the conversation", len(running(j, killed.session_id)) == 1,
            running(j, killed.session_id))
    of_volee = lambda: next((r for r in rows(j) if r["session_id"] == killed.session_id), {})
    j.check("volee sees that it rests", j.wait(lambda: state(of_volee()) in REST, 40, 1),
            of_volee() or "it is not listed")
    known = of_volee()
    j.say("volee calls it {!r}, Claude Code {!r}".format(
        known.get("name"), (killed.listed() or {}).get("name")))
    j.check("and volee lists it once, alive", known.get("alive") is True and len(
        [row for row in rows(j) if row["session_id"] == killed.session_id]) == 1, known)
    j.check("it was not told twice", once(j, killed, "My answer: Rhone"), killed.prompts()[-2:])

    # ---- 7. ended while it asks: `x`, and its mission closes ------------------------------------------
    mission = j.prefix + "-goal"
    boss = j.agent("boss", "Reply with the single word ready.")
    j.require("the coordinator rests", j.wait(boss.resting, 90, 1))
    link = lambda *words: j.wait(lambda: j.volee("link", *words).returncode == 0, 30, 2)
    j.require("it is linked", link(boss.session_id, "mission", mission))
    quits = asking(j, ui, "quits", "Which lake?", "Lake", "Annecy", "Leman")
    j.require("the one that asks is its worker",
              link(quits.session_id, "worker", "--mission", mission))
    end(j, quits, signal.SIGTERM)
    j.require("its question stays, of an ended session", ui.sees("Which lake?", X, timeout=40),
              listed(j).get(quits.name))
    before = len(quits.prompts())
    refused = j.volee("mission", "close", mission)
    j.check("the mission does not close, and the refusal says how to go on",
            refused.returncode != 0 and quits.name in refused.stderr
            and "set it aside there with `x`" in refused.stderr,
            (refused.returncode, refused.stdout[-300:], refused.stderr[-500:]))
    ui.show("the question of an ended worker")
    time.sleep(1)
    ui.keys("x")
    j.check("x sets the question aside", ui.lacks("Which lake?", timeout=30))
    closed = lambda: j.volee("mission", "close", mission)
    # Its coordinator may be reading that its worker ended.
    j.require("the coordinator rests again", j.wait(boss.resting, 90, 1), boss.listed())
    last = []
    j.check("the mission closes", j.wait(
        lambda: last.append(closed()) or last[-1].returncode == 0, 60, 3),
        [(done.returncode, done.stderr[-400:]) for done in last[-1:]])
    j.check("and is no longer listed", j.wait(
        lambda: mission not in j.volee("mission", "ls").stdout, 30, 1))
    j.check("nothing was written to the agent, and nothing started it again",
            len(quits.prompts()) == before and not running(j, quits.session_id),
            quits.prompts()[-1:])

    j.check("no real sound was played", not os.path.exists(real), J.read_text(real))
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("waits-in-text", run, sandbox="alpha", description=__doc__)
