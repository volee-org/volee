"""A finished mission is closed, under each position of good practice (ADR 0079, 5.14).

A repository of the run's own. `space a w` launches missions that one agent does (haiku). The
delay `close_after` is lowered to 20 s by the daemon's environment. With `close_finished` set
to `never` a finished mission stays and nothing is said; with `propose` an advice offers to
close it, nothing moves before the yes, and the yes closes it as `space a c` does (when volee
answers that the mission moved meanwhile and closes nothing, the journey does what a person
would: it answers the advice that comes back, once); with
`look_after` volee closes by itself only what is entirely over, and the Journal says each
reason a person will meet, once: its branch is not in the base, its worktree holds a change.
Nobody is stopped meanwhile. Once the person merged the branch and took the change back, the
mission is closed by itself: its agent, at rest, is stopped and keeps its conversation, its
worktree is removed, and the Journal says what was done and where to find it. Judged by git, the Journal,
`volee mission show --json` and Claude Code's own list.

    python3 journeys/practice_close.py
"""
import os
import sqlite3

import common as C
import journey as J
from common import launch, listed, new_worker


# How volee says that a mission is not the quiet one it saw when it gave its advice.
MOVED = "moved since volee saw the mission quiet"


def run(j):
    shop = j.scratch_repository("shop")
    J.write_claude_json(j.claude_config, [j.workdir, shop])
    J.write_text(os.path.join(shop, "cart.txt"), "apples\npears\nplums\n")
    j.env.update(VOLEE_CLOSE_AFTER_SECS="20")

    def git(*args, cwd=shop):
        return j.run(["git", "-C", cwd, *args], env=j.env).stdout.strip()
    git("add", "-A")
    git("commit", "-qm", "feat: a cart")

    def settle(position):
        j.stop_daemon()
        j.config('practice = {{ position = "propose", apart = {{ close_finished = "{}" }} }},\n'
                 .format(position))
        j.require("the daemon starts, close_finished = " + position, j.start_daemon())

    def journal(name):
        store = sqlite3.connect("file:" + os.path.join(j.state_dir, "volee.db") + "?mode=ro",
                                uri=True, timeout=5)
        try:
            return list(store.execute(
                "SELECT kind, automatic, message FROM journal WHERE branch = ? OR message "
                "LIKE ? ORDER BY id", (name, "%" + name + "%")))
        finally:
            store.close()

    def closes(name):
        return [said for kind, _, said in journal(name) if kind == "close"]

    def closed(name):
        return bool(C.card(j, name).get("closed_on"))

    def finished(name):
        # A step its agent only proposed stays `next`: it holds nothing.
        states = C.steps(j, name)
        return "done" in states and "doing" not in states

    def alive(name):
        return C.listed_session(j, name) is not None

    def mission(ui, name, task):
        new_worker(j, ui, shop, name, task)
        session = launch(j, ui, name)
        j.require(name + ": volee lists its agent", j.wait(lambda: name in listed(j), 60),
                  ui.screen())
        j.require(name + ": what was asked is done", j.wait(lambda: finished(name), 240, 2),
                  j.volee("mission", "show", name).stdout)
        j.require(name + ": its agent rests", j.wait(
            lambda: C.state(listed(j).get(name)) in C.REST, 120, 2), listed(j).get(name))
        return session

    # ---- never ---------------------------------------------------------------------------
    j.volee("repos", "add", shop)
    settle("never")
    ui = j.interface(cwd=shop)
    j.require("the Tree is up", C.up(ui))
    first = j.prefix + "-count"
    mission(ui, first, "How many lines does cart.txt have? Read it and answer. Change nothing.")
    C.to_tree(ui)
    j.still(lambda: closed(first), quiet=45, timeout=50)
    j.check("never: the finished mission stays open", not closed(first), C.card(j, first))
    j.check("never: its agent is still there", alive(first))
    j.check("never: the Journal says nothing of a close", not closes(first), journal(first))
    j.check("never: no advice in the row", "advice:" not in ui.screen(), ui.screen()[:400])
    ui.show("close_finished = never")
    j.check("q quits", C.quits(ui))

    # ---- propose -------------------------------------------------------------------------
    settle("propose")
    ui = j.interface(cwd=shop)
    j.check("propose: an advice offers to close it",
            ui.sees("advice:", "is finished", timeout=120), ui.screen()[:600])
    ui.show("close_finished = propose, the row")
    j.check("propose: nothing is closed before the yes", not closed(first) and alive(first))
    ui.keys("!")
    j.check("!: the window of the advice says what the yes does",
            ui.sees("closes it now", timeout=15), ui.screen())
    ui.show("the advice")
    ui.keys("y")

    def refused():
        """What volee said when it did not close on the yes, the mission having moved meanwhile."""
        return [said for kind, _, said in journal(first)
                if kind == "advice" and "it was NOT done" in said and MOVED in said]
    j.wait(lambda: closed(first) or refused(), 90, 1)
    if not closed(first) and refused():
        # volee judges again right before it closes. A hook of the agent that came between the
        # advice and the yes (Claude Code tells that a session waits, about a minute after its
        # turn) makes the mission one that moved: volee closes nothing, and says it proposes
        # again. A person reads that and answers the advice that comes back: so does the
        # journey, once. A second refusal is a failure.
        j.say("the yes was not done, the mission having moved meanwhile: the journey waits for the "
              "advice to come back and answers yes once more, once only. volee said: " + refused()[-1])
        j.check("refused, volee says that nothing was stopped and that it proposes to close again",
                "Nothing was stopped and nothing was removed" in refused()[-1]
                and "proposes to close it again" in refused()[-1], refused()[-1])
        j.check("refused, nothing was closed and its agent is still there",
                not closed(first) and alive(first))
        j.wait(lambda: "advice:" not in ui.screen(), 30, 1)
        j.check("the advice comes back once the mission is quiet again",
                ui.sees("advice:", "is finished", timeout=240), ui.screen()[:600])
        ui.keys("!")
        j.check("!: its window says again what the yes does",
                ui.sees("closes it now", timeout=15), ui.screen())
        ui.keys("y")
        j.wait(lambda: closed(first) or len(refused()) > 1, 90, 1)
    j.check("y: the mission is closed", closed(first), journal(first))
    j.check("and its agent was stopped, as the close by hand does",
            j.wait(lambda: not alive(first), 30, 1))
    j.wait(lambda: any(kind == "advice" for kind, _, _ in journal(first)), 15, 1)
    j.check("and the Journal says it was on the yes",
            any(kind == "advice" and "You answered yes" in said
                for kind, _, said in journal(first)), journal(first))
    j.say("Journal, {}: {}".format(first, journal(first)))
    j.check("q quits", C.quits(ui))

    # ---- look_after ----------------------------------------------------------------------
    settle("look_after")
    ui = j.interface(cwd=shop)
    j.require("the Tree is up", C.up(ui))
    second = j.prefix + "-cherries"
    session = mission(
        ui, second, "Add the line cherries at the end of cart.txt with your edit tool, then "
        "run `git add cart.txt` and then `git commit -m \"feat: cherries\"`, each alone in one "
        "Bash call. Do nothing else, and propose no next step.")
    # An agent may propose a next step whatever it was told: volee never closes past one
    # by itself, so the person takes it out of the list, as they would.
    for action in C.card(j, second).get("actions", []):
        if action.get("state") == "next":
            took = j.volee("mission", "drop", second, str(action["id"]))
            j.say("its agent proposed action {}: dropped ({})".format(
                action["id"], (took.stdout or took.stderr).strip()[:160]))
    C.to_tree(ui)
    branch = "mission/" + second
    tree = os.path.join(shop, ".claude", "worktrees", second)
    j.require("its work is committed on its branch",
              "cherries" in git("show", branch + ":cart.txt"), git("branch", "-a"))

    def said(*words):
        return [line for line in closes(second) if all(word in line for word in words)]

    # Its branch is not in the base: nothing at all is done, and its agent is not stopped.
    j.check("look_after, a branch that is not merged: it stays open and the Journal says so",
            j.wait(lambda: said("stays open", "would stay"), 300, 2), journal(second))
    j.check("nothing was removed and its agent was not stopped",
            os.path.isdir(tree) and branch in git("branch") and not closed(second)
            and alive(second), git("branch"))
    count = len(closes(second))
    j.still(lambda: len(closes(second)) != count, quiet=45, timeout=50)
    j.check("and the same reason is written once", len(closes(second)) == count, closes(second))

    # The person merges it, and a change is left in its worktree.
    git("merge", "-q", "--no-edit", branch)
    j.require("the person merges it into main", "cherries" in git("show", "main:cart.txt"))
    J.write_text(os.path.join(tree, "cart.txt"), "apples\npears\nplums\ncherries\nfigs\n")
    before = set(closes(second))
    j.check("a worktree with a change: it stays open and the Journal says so",
            j.wait(lambda: set(closes(second)) - before, 120, 2), journal(second))
    j.say("the change: {}".format(sorted(set(closes(second)) - before)))
    j.check("the change is still there", "figs" in (J.read_text(
        os.path.join(tree, "cart.txt")) or "") and not closed(second))
    j.check("and its agent is still not stopped", alive(second))

    # The person takes the change back: it is entirely over.
    git("checkout", "--", "cart.txt", cwd=tree)
    j.check("entirely over: the mission is closed by itself",
            j.wait(lambda: closed(second), 150, 2), journal(second))
    j.check("the Journal says it was by itself, what was removed and where to find it",
            j.wait(lambda: [line for kind, automatic, line in journal(second)
                            if kind == "close" and automatic and "by itself" in line
                            and "History" in line and "To stop this" in line], 15, 1),
            journal(second))
    j.check("its agent, at rest, was stopped by the close",
            j.wait(lambda: not alive(second), 30, 1))
    agent = J.Agent(j, second, session["sessionId"], None)
    j.check("its conversation stays", bool(agent.prompts()), agent.prompts()[:1])
    j.check("and the Journal says how to take it up again",
            any("keeps its conversation" in line for line in closes(second)), closes(second))
    j.check("its worktree is removed and its work is in main",
            not os.path.isdir(tree) and "cherries" in git("show", "main:cart.txt"),
            git("worktree", "list"))
    j.say("Journal, {}: {}".format(second, journal(second)))
    ui.show("close_finished = look_after, closed by itself")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("practice-close", run, description=__doc__)
