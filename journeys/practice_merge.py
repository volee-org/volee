"""The merge by itself under each position of good practice (ADRs 0079 and 0083).

The repository declares its check. Real haiku workers, each in a worktree of its own, commit a
tested work. With `auto_merge` set to `never` for the project nothing moves and nothing is said;
with `propose` an advice offers the merge and yes merges it; with `look_after` it merges by
itself. A work that was never tested is not merged by itself, the Journal says why, and the
person merges it with `m`. Judged by git and the Journal.

    python3 journeys/practice_merge.py
"""
import json
import os
import sqlite3
import time

import common as C
import journey as J

MAKE = ("Run `mkdir -p trials`, then create the file trials/{name} with your edit tool, with "
        "exactly one line: {word}. ")
RUN = "Then run `{check}` alone in one Bash call. "
COMMIT = ("Then run `git add trials/{name}` and then `git commit -m \"trial: {word}\"`, each "
          "alone in one Bash call. ")
END = "Do nothing else on your own initiative, whatever the result, and run no other command."


def run(j):
    check = "test -d trials"
    git = j.sandbox.git

    def settle(position):
        j.stop_daemon()
        j.config('practice = {{ position = "propose", projects = {{ [{}] = {{ position = '
                 '"propose", apart = {{ auto_merge = "{}" }} }} }} }},\n'
                 'repos = {{ [{}] = {{ path = {}, check = {} }} }},\n'.format(
                     json.dumps(j.sandbox.name), position, json.dumps(j.sandbox.name),
                     json.dumps(j.sandbox.path), json.dumps(check)))
        j.require("the daemon starts, auto_merge = " + position, j.start_daemon())

    def worker(label, tested=True):
        name = "{}-{}.txt".format(j.prefix, label)
        task = (MAKE + (RUN if tested else "") + COMMIT + END).format(
            name=name, word=label, check=check)
        agent = j.agent(label, task, mode="acceptEdits",
                        extra=["-w", j.prefix + "-" + label, "--allowedTools", "Bash"])
        j.require(label + " commits", j.wait(lambda: commits(label), 150, 1))
        j.require(label + " finishes its turn", j.wait(agent.resting, 90, 1))
        return agent

    def branch(label):
        return "worktree-" + j.prefix + "-" + label

    def commits(label):
        return git("log", "--format=%s", "main.." + branch(label)).stdout.splitlines()

    def in_main(label):
        return git("merge-base", "--is-ancestor", branch(label), "main").returncode == 0

    def lines(label):
        store = sqlite3.connect("file:" + os.path.join(j.state_dir, "volee.db") + "?mode=ro",
                                uri=True, timeout=5)
        try:
            return list(store.execute("SELECT kind, message FROM journal WHERE branch = ? "
                                      "ORDER BY id", (branch(label),)))
        finally:
            store.close()

    # ---- never ---------------------------------------------------------------------------
    settle("never")
    first = worker("a")
    ui = j.interface()
    j.require("the work of a is finished", ui.sees(first.name, timeout=40))
    j.still(lambda: in_main("a"), quiet=40, timeout=45)
    j.check("never: nothing is merged", not in_main("a"))
    j.check("never: the Journal says nothing of it", not lines("a"), lines("a"))
    j.check("never: no advice in the row", "advice:" not in ui.screen(), ui.screen()[:400])
    ui.show("auto_merge = never")
    j.check("q quits", C.quits(ui))

    # ---- propose -------------------------------------------------------------------------
    settle("propose")
    ui = j.interface()
    j.check("propose: an advice offers the merge", ui.sees("advice:", "can merge", timeout=120),
            ui.screen()[:600])
    ui.show("auto_merge = propose, the row")
    j.check("propose: nothing is merged before the yes", not in_main("a"), lines("a"))
    ui.keys("!")
    j.check("!: the window of the advice", ui.sees("merges", "now", timeout=15))
    ui.show("the advice")
    ui.keys("y")
    j.check("y: it is merged", j.wait(lambda: in_main("a"), 60, 1), lines("a"))
    j.wait(lambda: any(kind == "merge" for kind, _ in lines("a")), 15, 1)
    j.check("and the Journal says it was on the yes to the advice",
            any("on your yes to the advice" in said for _, said in lines("a")), lines("a"))
    j.say("Journal, a: {}".format(lines("a")))
    j.check("q quits", C.quits(ui))

    # ---- look_after ----------------------------------------------------------------------
    settle("look_after")
    worker("b")
    j.check("look_after: the tested work merges by itself",
            j.wait(lambda: in_main("b"), 240, 2), lines("b"))
    j.wait(lambda: any(kind == "merge" for kind, _ in lines("b")), 15, 1)
    j.check("and the Journal says it was by itself",
            any("Merged automatically" in said for _, said in lines("b")), lines("b"))
    j.say("Journal, b: {}".format(lines("b")))

    # ---- the proof -----------------------------------------------------------------------
    untested = worker("c", tested=False)
    j.check("never tested: the Journal says why it is not merged by itself",
            j.wait(lambda: any(kind == "proof" for kind, _ in lines("c")), 180, 2), lines("c"))
    j.check("and it is not merged", not in_main("c"), lines("c"))
    j.say("Journal, c: {}".format(lines("c")))
    ui = j.interface()
    j.require("the work of c is there", ui.card(untested.name, timeout=60))
    ui.keys("o")
    j.check("o: the proof says never tested", ui.sees("never tested", timeout=40))
    ui.keys("m")
    j.check("m: the merge window says it too, above the key",
            ui.sees("never tested", "y merge", timeout=15))
    ui.show("the merge window, never tested")
    time.sleep(1)  # Keys are dropped for half a second after what opens or ends by itself.
    ui.keys("y")
    j.check("the person merges it all the same", j.wait(lambda: in_main("c"), 60, 1), lines("c"))
    j.wait(lambda: any(kind == "merge" for kind, _ in lines("c")), 15, 1)
    j.check("and the Journal does not say it went by itself",
            [said.startswith("Merged worktree-") for kind, said in lines("c") if kind == "merge"]
            == [True], lines("c"))
    ui.keys("Escape")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("practice-merge", run, sandbox="alpha", description=__doc__)
