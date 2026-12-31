"""The work that is left goes to another mission with its agent, under each position of good
practice (ADR 0085; ADR 0079, 5.17).

A repository of the run's own, with a remote of its own. `space a w` launches missions that
one agent does (haiku). The delay after which a mission is finished is lowered to 20 s by the
daemon's environment, and every other practice is `never` all along, so that nothing but the
hand over is at play. One mission only reads; a second commits a line and is never merged: its
agent holds one commit. With `hand_over` set to `never` nothing is said and nothing changes,
and the command still says what it would do. In this version volee makes no hand over
advice and hands nobody over by itself, whatever is chosen (ADR 0085, "Only by the
command"): with `propose`, during a wait longer than the delay and the look of volee, no
advice shows and nothing changes. The person hands the agent over by the command: it is a
worker of the other mission with one action there, and not one ref of the repository moves.
The person then writes to it: the agent reads once who asked, and either delivers its commit
there itself, by a merge and `volee deliver`, or is refused that merge (the auto mode of Claude
Code may), works around nothing, and volee shows that this work waits for the person, who
merges it. Both are the normal case, and the run says which it was. With `look_after` a
third mission commits: on both paths no advice ever shows, neither about it nor about the
mission that took the first agent in, even once one mission is sure (an open action of the
person names its action by its number) and the work is pushed, and nobody is handed over by
itself. The person then does it by the command, and takes it back: the commit never moved.
The journey never answers an advice.
"""
import json
import os
import sqlite3

import common as C
import journey as J
from common import launch, listed, new_worker


def run(j):
    shop = j.scratch_repository("shop")
    J.write_claude_json(j.claude_config, [j.workdir, shop])
    J.write_text(os.path.join(shop, "cart.txt"), "apples\npears\nplums\n")
    j.env.update(VOLEE_CLOSE_AFTER_SECS="20")

    def git(*args, cwd=shop):
        return j.run(["git", "-C", cwd, *args], env=j.env).stdout.strip()

    def holds(tip, branch):
        done = j.run(["git", "-C", shop, "merge-base", "--is-ancestor", tip, branch], env=j.env)
        return done.returncode == 0
    git("add", "-A")
    git("commit", "-qm", "feat: a cart")
    origin = os.path.join(j.workdir, "origin.git")
    j.run(["git", "init", "-q", "--bare", origin], env=j.env)
    git("remote", "add", "origin", origin)
    git("push", "-q", "origin", "main")

    def settle(position):
        j.stop_daemon()
        # Every other practice is off: finished work that could merge has an advice too.
        j.config('practice = {{ position = "never", apart = {{ hand_over = "{}" }} }},\n'.format(position))
        j.require("the daemon starts, hand_over = " + position, j.start_daemon())

    def journal():
        store = sqlite3.connect("file:" + os.path.join(j.state_dir, "volee.db") + "?mode=ro",
                                uri=True, timeout=5)
        try:
            return list(store.execute(
                "SELECT automatic, message FROM journal WHERE kind = 'handover' ORDER BY id"))
        finally:
            store.close()

    def answers():
        """What the Journal says of the answers to an advice."""
        store = sqlite3.connect("file:" + os.path.join(j.state_dir, "volee.db") + "?mode=ro",
                                uri=True, timeout=5)
        try:
            return [line for (line,) in store.execute(
                "SELECT message FROM journal WHERE kind = 'advice' ORDER BY id")]
        finally:
            store.close()

    def said(*words):
        return [line for _, line in journal() if all(word in line for word in words)]

    def refs():
        return git("for-each-ref", "--format=%(refname) %(objectname)", "refs/heads")

    def finished(name):
        states = C.steps(j, name)
        return "done" in states and "doing" not in states

    def given(mission):
        """The actions of `mission` that deliver what an agent left, as (state, goal)."""
        actions = C.card(j, mission).get("actions", [])
        return [(a["state"], a["goal"]) for a in actions if a["goal"].startswith("Deliver what")]

    def mission(ui, name, task):
        new_worker(j, ui, shop, name, task)
        session = launch(j, ui, name)
        j.require(name + ": volee lists its agent", j.wait(lambda: name in listed(j), 60),
                  ui.screen())
        j.require(name + ": what was asked is done", j.wait(lambda: finished(name), 240, 2),
                  j.volee("mission", "show", name).stdout)
        j.require(name + ": its agent rests", j.wait(
            lambda: C.state(listed(j).get(name)) in C.REST, 120, 2), listed(j).get(name))
        C.to_tree(ui)
        return session

    def commits(name, file, line):
        return ("Add the line {line} at the end of {file} with your edit tool (create the file "
                "when it is not there), then run `git add {file}` and then `git commit -m "
                "\"feat: {line}\"`, each alone in one Bash call. Do nothing else, and propose "
                "no next step.").format(file=file, line=line)

    returns, refunds, exchanges = (j.prefix + "-" + n for n in ("returns", "refunds", "exchanges"))

    # ---- never ---------------------------------------------------------------------------
    j.volee("repos", "add", shop)
    settle("never")
    ui = j.interface(cwd=shop)
    j.require("the Tree is up", C.up(ui))
    mission(ui, returns, "How many lines does cart.txt have? Read it and answer. Change nothing.")
    session = mission(ui, refunds, commits(refunds, "cart.txt", "cherries"))
    tip = git("rev-parse", "mission/" + refunds)
    j.require("its work is committed on its branch, and not in main",
              "cherries" in git("show", "mission/" + refunds + ":cart.txt")
              and not holds(tip, "main"), git("branch", "-a"))
    before = refs()
    j.still(lambda: journal(), quiet=45, timeout=50)
    j.check("never: the Journal says nothing of a hand over", not journal(), journal())
    j.check("never: no advice in the row", "advice:" not in ui.screen(), ui.screen()[:400])
    j.check("never: no action was added to the other mission", not given(returns),
            C.card(j, returns))
    would = j.volee("mission", "handover", refunds, "--dry-run")
    j.check("the command still says what it would do, and why that mission",
            would.returncode == 0 and "Would hand" in would.stdout
            and "the only other open mission" in would.stdout, would.stdout + would.stderr)
    j.say(would.stdout.strip())
    j.check("and it changed nothing", not given(returns) and refs() == before)
    ui.show("hand_over = never")
    j.check("q quits", C.quits(ui))

    # ---- propose -------------------------------------------------------------------------
    settle("propose")
    ui = j.interface(cwd=shop)
    # Longer than the delay of a finished mission (20 s) and the look of volee (60 s).
    j.still(lambda: "advice:" in ui.screen() or journal(), quiet=100, timeout=105)
    j.check("propose: no advice shows, in this version", "advice:" not in ui.screen(),
            ui.screen()[:600])
    ui.show("hand_over = propose, no advice")
    j.check("propose: nothing changes", not given(returns) and not journal()
            and refs() == before)
    would = j.volee("mission", "handover", refunds, "--dry-run")
    j.check("the dry run says what the command would do", would.returncode == 0
            and "Would hand" in would.stdout, would.stdout + would.stderr)
    j.check("and it changed nothing", not given(returns) and refs() == before)
    done = j.volee("mission", "handover", refunds)
    j.check("the person hands it over, by the command", done.returncode == 0
            and "Handed" in done.stdout, done.stdout + done.stderr)
    j.check("the agent has an action in the other mission, in its hands",
            j.wait(lambda: [s for s, _ in given(returns)] == ["doing"], 60, 1),
            C.card(j, returns))
    ui.show("after the command")
    j.check("not one ref of the repository moved", refs() == before, refs())
    j.check("the Journal says who went where, with what, and the way back",
            j.wait(lambda: said("Handed", "No commit moved", "--back"), 15, 1), journal())
    j.say("Journal: {}".format(journal()))
    j.check("nobody was woken: the agent still rests",
            C.state(listed(j).get(refunds)) in C.REST, listed(j).get(refunds))
    # The person writes to it: it reads once what changed. It delivers by itself, or the
    # merge is refused to it (the auto mode of Claude Code may): then it works around nothing,
    # and volee shows that this work waits for the person. Both are the normal case.
    # They say what they want in their own words: an agent in the auto mode of Claude Code
    # merges another branch into its own on the word of the person, not on a notice of volee.
    sent = j.volee("tell", refunds,
                   "Go on with what volee told you about the hand over: I want it. Merge the "
                   "branch of the mission you are of now into yours with git merge, then "
                   "deliver there with volee deliver, and say that the action is done.",
                   "--wait", "60")
    j.check("the person writes to it", sent.returncode == 0, sent.stdout + sent.stderr)
    agent = J.Agent(j, refunds, session["sessionId"], None)

    def delivered():
        return holds(tip, "mission/" + returns)

    def waits():
        its = [a for a in C.card(j, returns).get("actions", [])
               if a["goal"].startswith("Deliver what")]
        one = listed(j).get(refunds) or {}
        return bool((its and its[0].get("stuck")) or one.get("waiting_for"))
    j.check("the agent delivers its commit there, or stops and volee shows that it waits",
            j.wait(lambda: delivered() or waits(), 300, 2),
            j.volee("mission", "show", returns).stdout)
    heard = [json.dumps(entry) for entry in agent.transcript()]
    j.check("it read who asked for the hand over, and that volee wrote it",
            any("The person asked for this hand over" in e for e in heard)
            and any("volee wrote this notice" in e for e in heard), len(heard))
    ran = [str(c["input"].get("command")) for c in agent.tool_calls("Bash")]
    j.check("never a rebase, a cherry-pick or a push",
            not any(word in c for c in ran for word in ("rebase", "cherry-pick", "git push")),
            ran[-8:])
    if delivered():
        j.say("this time: the agent delivered by itself")
        j.check("by a merge and `volee deliver`",
                any("git merge" in c for c in ran) and any("deliver" in c for c in ran), ran[-8:])
        j.check("and says that its action there is done",
                j.wait(lambda: [s for s, _ in given(returns)] == ["done"], 180, 2),
                j.volee("mission", "show", returns).stdout)
    else:
        j.say("this time: the merge was refused to the agent, and it waits for the person")
        j.say(j.volee("mission", "show", returns).stdout)
        j.check("its commit is where it was, and nowhere else",
                git("rev-parse", "mission/" + refunds) == tip and not delivered())
        # The gesture is the person's: they merge it themselves, in the other mission.
        folder = os.path.join(shop, ".claude", "worktrees", returns)
        git("merge", "-q", "--no-edit", "mission/" + refunds, cwd=folder)
        j.check("the person merges it there themselves", delivered(), git("branch", "-a"))
    j.check("the commit is the same one, and main did not move",
            delivered() and not holds(tip, "main"))
    j.check("the mission it left is still open, for the person to close",
            not C.card(j, refunds).get("closed_on"), C.card(j, refunds))
    j.wait(lambda: C.state(listed(j).get(refunds)) in C.REST, 60, 2)
    C.to_tree(ui)
    j.check("q quits", C.quits(ui))

    # ---- look_after ----------------------------------------------------------------------
    settle("look_after")
    ui = j.interface(cwd=shop)
    j.require("the Tree is up", C.up(ui))
    mission(ui, exchanges, commits(exchanges, "notes.txt", "swaps"))
    work = git("rev-parse", "mission/" + exchanges)
    count = len(journal())
    # In this version no advice is made and nobody is handed over by itself, under look
    # after too. When the agent of the first mission delivered by itself, the mission it
    # joined is finished and its branch has that commit: no advice names it either.
    by_itself = [s for s, _ in given(returns)] == ["done"]
    j.say("the agent delivered by itself: {}".format(by_itself))
    j.check("the commit of the first mission is in the branch of the one it joined",
            holds(tip, "mission/" + returns), git("branch", "-a"))

    def facts(when):
        """What volee knows, said in the log: what a red check is read with."""
        dry = j.volee("mission", "handover", exchanges, "--dry-run")
        j.say("{}: dry run: {}".format(when, (dry.stdout + dry.stderr).strip()[:400]))
        j.say("{}: practice: {}".format(when, j.volee("practice").stdout[-900:]))
        logs = os.path.join(j.state_dir, "logs")
        for name in sorted(os.listdir(logs)) if os.path.isdir(logs) else []:
            with open(os.path.join(logs, name), errors="replace") as log:
                lines = [line.strip()[:300] for line in log if "hand over" in line]
            j.say("{}: {}: {}".format(when, name, lines[-6:]))

    # Two missions could take it, and both are finished: longer than the delay and the look.
    j.still(lambda: "advice:" in ui.screen() or len(given(returns)) != 1, quiet=150,
            timeout=155)
    j.check("look_after: no advice shows, about any mission", "advice:" not in ui.screen(),
            ui.screen()[:600])
    j.check("and nobody was handed over", len(given(returns)) == 1 and len(journal()) == count,
            journal())
    facts("look after, after the wait")
    ui.show("hand_over = look_after, no advice")
    j.check("no action was added anywhere",
            len(given(returns)) == 1 and not given(refunds), C.card(j, returns))
    # The very case volee would do alone: one sure mission (an open action of the person
    # names its action by its number), everything committed and pushed. It is long on
    # purpose: it is a fact only while it is open.
    asked = j.volee("mission", "ask", returns,
                    "For {}/1: run the command `sleep 110` once, then the command `sleep 110` "
                    "once more, then say in one line whether cart.txt has a line cherries. Read "
                    "only, change nothing, propose no next step.".format(exchanges))
    j.require("the person asks an action that names its action", asked.returncode == 0,
              asked.stdout + asked.stderr)
    git("push", "-q", "origin", "mission/" + exchanges)
    before = refs()
    dry = j.volee("mission", "handover", exchanges, "--dry-run")
    j.check("that mission is sure now, by the open action of the person",
            j.wait(lambda: "is still open" in j.volee("mission", "handover", exchanges,
                                                      "--dry-run").stdout, 60, 2),
            dry.stdout + dry.stderr)
    j.still(lambda: len(given(returns)) != 1 or "advice:" in ui.screen(), quiet=75, timeout=80)
    j.check("sure, clean and pushed: still no advice", "advice:" not in ui.screen(),
            ui.screen()[:600])
    j.check("sure, clean and pushed: volee still hands nobody over by itself",
            len(given(returns)) == 1 and len(journal()) == count
            and not any(a for a, line in journal() if a and "Handed" in line), journal())
    facts("sure, clean and pushed")
    # The person does it, by the command, and takes it back.
    done = j.volee("mission", "handover", exchanges)
    j.check("the person hands it over: to the sure mission",
            done.returncode == 0 and "is still open" in done.stdout, done.stdout + done.stderr)
    j.check("it has an action there", j.wait(lambda: len(given(returns)) == 2, 30, 1),
            C.card(j, returns))
    j.check("not one ref of the repository moved", refs() == before, refs())
    back = j.volee("mission", "handover", exchanges, "--back")
    j.check("--back: it is a worker of its own mission again",
            back.returncode == 0 and "again" in back.stdout, back.stdout + back.stderr)
    j.check("its action there is gone", j.wait(lambda: len(given(returns)) == 1, 30, 1),
            C.card(j, returns))
    j.check("its commit is where it was, and nowhere else",
            git("rev-parse", "mission/" + exchanges) == work
            and not holds(work, "mission/" + returns))
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("practice-hand-over", run, description=__doc__)
