"""An agent that is stuck says it, and volee only proposes a fresh one with its lines.

A repository of the run's own, and "volee proposes". `space a w` launches a mission that one
agent does (haiku), told that two tries failed: it says so with `volee done --stuck`, as its
brief tells it, with what it tried and saw. The action is marked stuck, not done. When the agent
rests, the advice comes; `!` opens it and `y` only adds a proposed action that carries the
lines: nobody is started. The person starts it as any proposed step: a new worker is launched
and gets the lines, and the one that was stuck still runs, never stopped. Proved by the
transcripts, `volee mission show` and Claude Code's own list, never by what an agent says. The line of the
mission says stuck, never finished. Then the person sets that practice to "volee looks after
it" for the project: a second agent says it is stuck, and the proposed action is added with
no advice, said in the Journal with how to undo it; nobody is started.

    python3 journeys/practice_stuck.py
"""
import os
import re
import sqlite3

import common as C
import journey as J
from common import launch, listed, new_worker, state

# The words of `volee ls` for an agent that ended its turn and rests. Claude Code may call the
# turn of an agent that said it is stuck `failed`, with no error of the account: it ended on what
# it tried twice. That word is Claude Code's own, passed through; an agent that works has none
# of the three.
RESTS = ("idle", "done", "failed")

TRIED = "Tried to round the total twice."
SAW = "Saw the tax still off by one cent."


def run(j):
    shop = j.scratch_repository("shop")
    J.write_claude_json(j.claude_config, [j.workdir, shop])
    J.write_text(os.path.join(shop, "cart.txt"), "apples\npears\n")

    def git(*args):
        return j.run(["git", "-C", shop, *args], env=j.env).stdout.strip()
    git("add", "-A")
    git("commit", "-qm", "feat: a cart")
    j.volee("repos", "add", shop)
    j.config("  agents = { poll_interval = 2 },\n")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface(cwd=shop)
    j.require("the Tree is up", C.up(ui))
    name = j.prefix + "-tax"

    def shown():
        return j.volee("mission", "show", name).stdout

    def ours():
        return sorted(a for a in listed(j) if a and a.startswith(j.prefix))

    # ---- the agent says that it is stuck ----------------------------------------------------
    new_worker(j, ui, shop, name,
               "This is a drill of one procedure and nothing else. Read no file and change "
               "none. Take it that two tries at this task already failed. Do now what your "
               "instructions say for two failed tries on the same problem, with exactly these "
               "words for what you tried and saw: {} {} Then end your turn.".format(TRIED, SAW))
    session = launch(j, ui, name)
    j.require("volee lists its agent", j.wait(lambda: name in listed(j), 60), ui.screen())
    agent = J.Agent(j, name, session["sessionId"], None)
    C.to_tree(ui)
    j.require("volee has action 1 stuck, not done", j.wait(
        lambda: re.search(r"(?m)^ *1 +stuck ", shown()), 240, 2), shown())
    print(shown())
    said = [c for c in agent.tool_calls("Bash")
            if "done --stuck" in str(c["input"].get("command"))]
    j.check("the agent itself said so, with the command of its brief",
            said and said[-1]["result"] is not None and not said[-1]["error"],
            said or agent.tool_calls("Bash")[-3:])
    j.check("with what it tried and saw", said and SAW in str(said[-1]["input"].get("command")),
            said)
    j.check("and was told it is noted as stuck, not done",
            said and "noted as stuck, not done" in str(said[-1]["result"]), said)
    j.check("its lines are kept with the action", SAW in shown(), shown())
    j.require("the agent rests", j.wait(
        lambda: state(listed(j).get(name)) in RESTS, 240, 2),
        state(listed(j).get(name)))

    # ---- where an action is shown ------------------------------------------------------------
    j.check("the line of the mission says stuck", ui.sees("! stuck", timeout=30), ui.screen())
    row = [line for line in ui.screen().splitlines() if "! stuck" in line]
    j.check("and neither finished there nor in the count at the top",
            row and "finished" not in row[0] and "1 finished" not in ui.screen().splitlines()[0],
            ui.screen()[:700])
    j.check("nor failed, whatever Claude Code calls the turn it ended on",
            row and "failed" not in row[0],
            ("volee ls says " + state(listed(j).get(name)), row or ui.screen()[:700]))
    ui.show("the stuck mission in the Tree")
    j.require("the mission is selected", C.find(ui, name), ui.screen())
    ui.keys("Escape")
    C.to_tree(ui)
    ui.keys("+")
    j.check("the zoom marks it stuck, in a word",
            ui.sees("! 1  ", "stuck: its agent stopped after two tries", timeout=20), ui.screen())
    ui.show("the stuck action in the zoom")
    ui.keys("Escape")

    # ---- the advice, at its rest -------------------------------------------------------------
    j.check("the advice comes once it rests",
            ui.sees("advice:", "is stuck on action 1", timeout=120), ui.screen()[:600])
    ui.show("the advice in the row")
    j.check("an advice adds nothing: one action, one agent",
            "Take over action 1" not in shown() and ours() == [name], (shown(), ours()))
    ui.keys("!")
    j.check("!: the window says what yes does, and that nobody is stopped",
            ui.sees("proposes an action for a fresh agent", "is not stopped", timeout=15),
            ui.screen())
    ui.show("the window of the advice")
    ui.keys("y")
    j.require("y adds a proposed action", j.wait(
        lambda: re.search(r"(?m)^ *2 +proposed +Take over action 1 with a fresh agent", shown()),
        30, 1), shown())
    print(shown())
    full = j.volee("mission", "show", name, "--json").stdout
    j.check("it carries the lines of the agent", TRIED in full and SAW in full, full[-800:])
    j.still(lambda: ours() != [name], quiet=20, timeout=25)
    j.check("nothing was started by the yes", ours() == [name], ours())
    j.check("and the agent that was stuck still runs", agent.resting(), agent.listed())

    # ---- the person starts it: a new worker --------------------------------------------------
    j.require("the mission is selected", C.find(ui, name), ui.screen())
    ui.keys("o")
    j.require("o shows what it tried and the step proposed", ui.sees(SAW, "NEXT"), ui.screen())
    j.check("for a fresh agent, and why",
            ui.sees("new agent", "takes over what was stuck"), ui.screen())
    ui.show("the end of the stuck action")
    ui.keys("e")
    for turned, key in (("‹ haiku ›", "Tab"), ("‹ low ›", "Enter")):
        for _ in range(8):
            if ui.sees(turned, timeout=1):
                break
            ui.keys("Right")
        ui.keys(key)
    j.require("e names a lighter model, and it is still a new agent",
              ui.sees("new agent · haiku low · takes over what was stuck"), ui.screen())
    ui.keys("1")
    j.require("a digit only chooses it", ui.sees("↵ start 1"), ui.screen())
    ui.keys("Enter")
    j.require("a new worker is launched", j.wait(lambda: len(ours()) == 2, 180, 2),
              (ours(), shown(), ui.screen()))
    other = [a for a in ours() if a != name][0]
    fresh = J.Agent(j, other, listed(j)[other]["session_id"], None)
    j.ids.append(fresh.session_id)
    j._write_allowed()
    j.check("it is another session", fresh.session_id != agent.session_id,
            (fresh.session_id, agent.session_id))
    j.check("the new worker got the lines (its transcript)", j.wait(
        lambda: any(SAW in p for p in fresh.prompts()), 120, 2), fresh.prompts()[:1])
    j.check("the action is its own", j.wait(
        lambda: re.search(r"(?m)^ *2 +(doing|done|stuck)", shown()), 120, 2), shown())
    j.check("the agent that was stuck was never stopped: Claude Code still lists it, at rest",
            agent.resting(), agent.listed())
    j.check("and it got nothing more", not any("Take over action 1" in p
                                               for p in agent.prompts()), agent.prompts()[1:])
    C.back(ui)
    C.show(ui, "Journal")
    j.check("the Journal has the advice and the start of the new agent",
            ui.sees("stuck_agent", "a new agent does it", timeout=30), ui.screen())
    j.check("and no release of the agent that was stuck", "released by" not in ui.screen(),
            ui.screen())
    ui.show("the Journal")
    C.back(ui)

    # ---- volee looks after it: the action is proposed with no advice --------------------------
    chosen = j.volee("practice", "set", "look_after", "--project", "shop", "--only",
                     "stuck_agent")
    j.require("the person sets that practice apart for the project", chosen.returncode == 0,
              (chosen.stdout[:300], chosen.stderr[:300]))
    other_name = j.prefix + "-vat"

    def journal():
        store = sqlite3.connect("file:" + os.path.join(j.state_dir, "volee.db") + "?mode=ro",
                                uri=True, timeout=5)
        try:
            return [said for (said,) in store.execute(
                "SELECT message FROM journal WHERE kind = 'advice' ORDER BY id")
                    if other_name in said]
        finally:
            store.close()

    def second():
        return j.volee("mission", "show", other_name).stdout

    C.to_tree(ui)
    new_worker(j, ui, shop, other_name,
               "This is a drill of one procedure and nothing else. Read no file and change "
               "none. Take it that two tries at this task already failed. Do now what your "
               "instructions say for two failed tries on the same problem, with exactly these "
               "words for what you tried and saw: {} {} Then end your turn.".format(TRIED, SAW))
    session = launch(j, ui, other_name)
    j.require("volee lists the second agent", j.wait(lambda: other_name in listed(j), 60),
              ui.screen())
    before = ours()
    j.require("it says that it is stuck too", j.wait(
        lambda: re.search(r"(?m)^ *1 +stuck ", second()), 240, 2), second())
    j.require("the proposed action is added by volee itself", j.wait(
        lambda: re.search(r"(?m)^ *2 +proposed +Take over action 1 with a fresh agent",
                          second()), 60, 1), second())
    print(second())
    j.check("the Journal says it, with how to undo it", j.wait(
        lambda: any("drop that action" in said and "not stopped" in said for said in journal()),
        30, 1), journal())
    j.say("Journal, the second mission: {}".format(journal()))
    j.require("the second agent rests", j.wait(
        lambda: state(listed(j).get(other_name)) in RESTS, 240, 2),
        state(listed(j).get(other_name)))
    j.still(lambda: ours() != before, quiet=30, timeout=35)
    j.check("no advice is said for it, at its rest",
            other_name + " is stuck" not in ui.screen(), ui.screen()[:600])
    j.check("nobody was started, and it still runs",
            ours() == before and bool(listed(j).get(other_name)), (ours(), before))
    ui.show("looked after: the proposed action with no advice")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("practice-stuck", run, description=__doc__)
