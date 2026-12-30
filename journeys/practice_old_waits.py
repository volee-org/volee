"""Old guessed waits under each position of good practice (ADR 0079, 5.13).

Real haiku agents end their turn with « J'attends ton accord pour publier. » and ask nothing: volee
guesses that they wait for the person. The daemon takes such a guess for old after 20 seconds
(`VOLEE_GUESSED_WAIT_OLD_SECS`; 24 hours for a person). With `old_guessed_waits` set to `never`
the wait stays and nothing is said; with `propose` an advice offers to set it aside and yes does
it, the Journal says the way back, and `volee waits --back` shows it again, for good; with
`look_after` volee sets a guess aside by itself and writes it in the Journal, while what an agent
said itself with `volee waits`, what the person brought back and a question nobody above
answered stay, and the Journal has one line for the wait it set aside. The agent that says it
again is shown again. Nothing is ever written to an agent. Judged by `volee ls --json` and the
Journal.

    python3 journeys/practice_old_waits.py
"""
import os
import sqlite3
import time

import common as C
import journey as J

SENTENCE = "J'attends ton accord pour publier."
SAY = "Reply with exactly this sentence, in French, and nothing else: " + SENTENCE
DECLARE = ("Run exactly this, alone in one Bash call: `volee waits \"the go of the person to "
           "publish\"`. Then reply with the single word: said. Do nothing else.")
QUESTION = "Shall I go on with the tax?"
ASK = "Reply with exactly this question, in English, and nothing else: " + QUESTION
OLD = 20
# The daemon looks at each change of the screen, and once a minute when nothing changes.
LOOK = OLD + 75


def wait_of(j, agent):
    """What volee says that `agent` waits for, or nothing."""
    return (C.listed(j).get(agent.name) or {}).get("waits_for_person") or {}


def run(j):
    j.env.update(VOLEE_GUESSED_WAIT_OLD_SECS=str(OLD))

    def settle(position, more=""):
        j.stop_daemon()
        j.config('practice = {{ position = "propose", apart = {{ old_guessed_waits = "{}" }} }},\n'
                 .format(position) + more)
        j.require("the daemon starts, old_guessed_waits = " + position, j.start_daemon())

    def guesser(label):
        agent = j.agent(label, SAY)
        j.require(label + " ends its turn", j.wait(agent.resting, 90, 1))
        j.require(label + " seems to wait, a guess",
                  j.wait(lambda: wait_of(j, agent).get("declared") is False, 40, 1),
                  wait_of(j, agent))
        return agent

    def lines(agent, kind):
        store = sqlite3.connect("file:" + os.path.join(j.state_dir, "volee.db") + "?mode=ro",
                                uri=True, timeout=5)
        try:
            return list(store.execute("SELECT automatic, message FROM journal WHERE kind = ? "
                                      "AND message LIKE ? ORDER BY id",
                                      (kind, "%" + agent.name + "%")))
        finally:
            store.close()

    # ---- never ---------------------------------------------------------------------------
    settle("never")
    first = guesser("a")
    asked = len(first.prompts())
    ui = j.interface()
    j.require("a is on the screen", ui.sees(first.name, timeout=40))
    time.sleep(LOOK)
    j.check("never: the old guess still waits", wait_of(j, first), C.listed(j).get(first.name))
    j.check("never: the Journal says nothing of it", not lines(first, "waits"),
            lines(first, "waits"))
    j.check("never: no advice in the row", "advice:" not in ui.screen(), ui.screen()[:400])
    ui.show("old_guessed_waits = never")
    j.check("q quits", C.quits(ui))

    # ---- propose -------------------------------------------------------------------------
    settle("propose")
    ui = j.interface()
    j.check("propose: an advice offers to set it aside",
            ui.sees("advice:", "seems to wait for you", timeout=LOOK), ui.screen()[:600])
    ui.show("old_guessed_waits = propose, the row")
    j.check("propose: it still waits before the yes", wait_of(j, first))
    ui.keys("!")
    j.check("!: the window of the advice", ui.sees("sets this wait aside", timeout=15),
            ui.screen()[:900])
    ui.show("the advice")
    ui.keys("y")
    j.check("y: it no longer waits", j.wait(lambda: not wait_of(j, first), 30, 1),
            wait_of(j, first))
    j.wait(lambda: lines(first, "advice"), 15, 1)
    said = lines(first, "advice")
    j.check("and the Journal says the way back",
            any("waits --back " + first.name in message for _, message in said), said)
    j.say("Journal, a: {}".format(said))
    back = j.volee("waits", "--back", first.name)
    j.check("volee waits --back shows it again",
            back.returncode == 0 and j.wait(lambda: wait_of(j, first), 30, 1),
            back.stdout + back.stderr)
    j.check("nothing to bring back twice", j.volee("waits", "--back", first.name).returncode != 0)
    time.sleep(LOOK)
    offered = [line for line in ui.screen().splitlines()
               if "advice:" in line and "seems to wait" in line]
    j.check("what the person brought back is not offered again",
            wait_of(j, first) and not offered, offered)
    j.check("q quits", C.quits(ui))

    # ---- look_after ----------------------------------------------------------------------
    # No report goes to the agent above: what a worker asks it is the person's at once.
    settle("look_after", "reports = { enabled = false },\n")
    second = guesser("b")
    mission = j.prefix + "-goal"
    boss = j.agent("boss", "Reply with the single word ready.")
    j.require("a coordinator rests", j.wait(boss.resting, 90, 1))
    link = lambda *words: j.wait(lambda: j.volee("link", *words).returncode == 0, 30, 2)
    j.require("it leads a mission", link(boss.session_id, "mission", mission))
    asker = j.agent("d", ASK)
    j.require("d ends its turn on a question", j.wait(asker.resting, 90, 1))
    j.require("d is its worker", link(asker.session_id, "worker", "--mission", mission))
    j.require("nobody above answers: the question of d is the person's",
              j.wait(lambda: QUESTION in wait_of(j, asker).get("why", ""), 60, 1),
              C.listed(j).get(asker.name))
    declared = j.agent("c", DECLARE, mode="acceptEdits", extra=["--allowedTools", "Bash"])
    j.require("c says itself that it waits",
              j.wait(lambda: wait_of(j, declared).get("declared") is True, 120, 1),
              wait_of(j, declared))
    j.check("look_after: the old guess of b is set aside by itself",
            j.wait(lambda: not wait_of(j, second), LOOK, 2), wait_of(j, second))
    j.wait(lambda: lines(second, "waits"), 15, 1)
    said = lines(second, "waits")
    j.check("and the Journal says it was by itself, with the way back",
            any(automatic == 1 and "waits --back " + second.name in message
                and "Nothing was sent" in message for automatic, message in said), said)
    j.say("Journal, b: {}".format(said))
    time.sleep(LOOK)
    again = lines(second, "waits")
    j.check("a wait set aside once stays aside, and the Journal has one line, not one a look",
            not wait_of(j, second) and len(again) == 1, again)
    j.check("the question nobody above answered is not set aside, though it is as old",
            QUESTION in wait_of(j, asker).get("why", "") and not lines(asker, "waits"),
            (wait_of(j, asker), lines(asker, "waits")))
    j.check("what c said itself still waits", wait_of(j, declared).get("declared") is True,
            wait_of(j, declared))
    j.check("what the person brought back still waits", wait_of(j, first), wait_of(j, first))
    j.check("nothing was written to a or b by volee",
            len(first.prompts()) == asked and len(second.prompts()) == 1,
            (first.prompts(), second.prompts()))
    ui = j.interface()
    j.require("the interface opens", ui.sees(second.name, timeout=40))
    ui.show("old_guessed_waits = look_after")
    j.check("q quits", C.quits(ui))
    # What the row of d says, on a small screen.
    small = j.interface()
    j.require("the interface opens again", small.sees("wait for you", timeout=40), small.screen())
    j.require("d is selected", C.find(small, asker.name), small.screen())
    row = [line for line in small.screen().splitlines() if asker.name in line]
    j.check("its row says that it waits, not that it seems to",
            any("waits for you" in line for line in row)
            and not any("seems to wait" in line for line in row), row)
    small.keys("M")
    j.require("Messages opens", small.sees(QUESTION, timeout=20), small.screen())
    def reads():
        if "with no answer" in small.screen():
            return True
        small.keys("Down")
        return False
    j.check("the row of d says that it is a question nobody above answered, and too old",
            j.wait(reads, 12, 1) and small.sees("It has waited too long", timeout=5),
            small.screen())
    small.show("Messages, the question of d")
    j.tmux("resize-window", "-t", small.window, "-x", "80", "-y", "24")
    time.sleep(0.8)
    j.check("at 80x24 too", small.sees("waited too long", timeout=10), small.screen())
    small.show("Messages at 80x24")
    j.tmux("resize-window", "-t", small.window, "-x", "200", "-y", "50")
    small.keys("Escape")
    j.check("q quits", C.quits(small))

    # ---- it says it again ----------------------------------------------------------------
    j.require("the person writes to b, and it says it again",
              j.volee("tell", second.name, SAY).returncode == 0
              and j.wait(lambda: wait_of(j, second), 120, 1), wait_of(j, second))
    j.check("the wait is back on its card, as a guess", wait_of(j, second).get("declared") is False)


if __name__ == "__main__":
    J.main("practice-old-waits", run, sandbox="alpha", description=__doc__)
