"""A launch under way is not released, not closed, and shares its folder with nobody (ADR 0061).

A project of the run's own, whose preparation lasts. While it is prepared, `volee release` and
`volee mission close` are refused and say why; once the agent (haiku) is there and rests, both go
through. A preparation that the person stopped is given up, its mission is closed, and no agent
starts after that. In a second project, with no preparation, an agent is released right after it
was launched: refused until it is seen. Then two launches of one name are typed at once in its
mission: two agents never have one worktree. What is said to be released or closed never runs.
Proved by Claude Code's own list, the folders of the sessions and the disk.

    python3 journeys/under_way.py
"""
import os
import threading
import time

import common as C
import journey as J
from common import REST, card, listed, state

LASTS = 25


def run(j):
    slow, quick = j.scratch_repository("slow"), j.scratch_repository("quick")
    J.write_claude_json(j.claude_config, [j.workdir, slow, quick])
    for repo in (slow, quick):
        j.volee("repos", "add", repo)
    j.require("the journey's daemon starts", j.start_daemon())
    # Tabs open there.
    ui = j.interface(cwd=quick)
    j.require("the Tree is up", C.up(ui))

    def agents(name):
        """The live sessions called `name`, as Claude Code lists them."""
        found = [s for s in j.claude_sessions(unfiltered=True)
                 if s.get("pid") and s.get("name") == name]
        for session in found:
            if session["sessionId"] not in j.ids:
                j.ids.append(session["sessionId"])
                j._write_allowed()
        return found

    def launch(repo, name, *more):
        # Nothing to greet: a model greeted back, asked what to do, and waited for the person.
        return j.volee("launch", "worker", repo, name, "Reply with the single word ready. Use no "
                       "tool, ask nothing, and end your turn.",
                       "--model", "haiku", "--effort", "low", *more)

    def rests(name):
        return j.wait(lambda: agents(name) and state(listed(j).get(name)) in REST, 180, 1)

    def said(done):
        return done.stdout + done.stderr

    # ---- while its project is prepared ----------------------------------------------------
    one, two = j.prefix + "-one", j.prefix + "-two"
    lasts = ["prepare", "agree", slow, "--run", "sleep {}".format(LASTS)]
    code = j.volee(*lasts).stdout.rsplit("--shown ", 1)[-1].split()[0]
    j.require("the person agrees to a preparation that lasts",
              j.volee(*lasts, "--shown", code).returncode == 0)
    done = launch(slow, one)
    j.require("its worktree is prepared first", "preparing" in done.stdout, said(done))
    no = j.volee("release", one)
    j.check("it is not released meanwhile", no.returncode != 0 and "Released" not in no.stdout
            and "prepared first" in said(no), said(no))
    no = j.volee("mission", "close", one, "--undone", "1")
    j.check("nor is its mission closed", no.returncode != 0 and "Closed the mission" not in no.stdout
            and "prepared first" in said(no), said(no))
    j.require("its agent comes all the same", rests(one), listed(j).get(one))
    done = j.volee("release", one)
    j.require("once it rests it is released", done.returncode == 0 and "Released" in done.stdout,
              said(done))
    j.check("and does not run any more", j.wait(lambda: not agents(one), 30, 1), agents(one))
    done = j.volee("mission", "close", one, "--undone", "1")
    j.check("its mission is closed", done.returncode == 0, said(done))

    done = launch(slow, two)
    j.require("another one is prepared", "preparing" in done.stdout, said(done))
    # Its card comes a moment after.
    j.require("the person stops that", j.wait(
        lambda: j.volee("prepare", "stop", two).returncode == 0, 15, 1), j.volee("ls").stdout)
    close = lambda: j.volee("mission", "close", two, "--undone", "1")
    no = close()
    j.check("closing its mission says what to do with it first", no.returncode != 0
            and "prepare give-up " + two in said(no), said(no))
    j.require("the person gives it up", j.wait(
        lambda: j.volee("prepare", "give-up", two).returncode == 0, 15, 1), j.volee("ls").stdout)
    closed = j.wait(lambda: two not in j.volee("mission", "ls").stdout
                    or close().returncode == 0, 30, 2)
    j.check("its mission can be closed", closed, "" if closed else said(close()))
    until = time.monotonic() + LASTS + 10
    came = []
    while time.monotonic() < until and not came:
        came = agents(two)
        time.sleep(1)
    j.check("and no agent of it starts after that", not came, came)

    # ---- right after the launch ------------------------------------------------------------
    three, twin = j.prefix + "-three", j.prefix + "-twin"
    launching = threading.Thread(target=launch, args=(quick, three))
    launching.start()
    j.require("a mission is opened with its agent on the way",
              j.wait(lambda: card(j, three), 30, 0.1))
    tries, wrong, released = 0, [], False
    while tries < 200 and not released:
        done = j.volee("release", three)
        tries += 1
        released = done.returncode == 0
        if released:
            j.check("it is said to be released only once it does not run",
                    not agents(three), said(done))
            continue
        if "Released" in done.stdout:
            wrong.append(done.stdout)
        time.sleep(0.5)
    launching.join()
    j.require("it is released in the end", released, said(done))
    j.check("it was refused until then ({} tries)".format(tries), tries > 1 and not wrong, wrong)
    time.sleep(5)
    j.check("and nothing starts it later", not agents(three), agents(three))

    # ---- one name twice ----------------------------------------------------------------------
    answers = {}

    def again(key):
        answers[key] = launch(quick, twin, "--mission", three)
    both = [threading.Thread(target=again, args=(key,)) for key in "ab"]
    for thread in both:
        thread.start()
        time.sleep(0.3)
    for thread in both:
        thread.join()
    good = [d for d in answers.values() if d.returncode == 0]
    j.require("at least one of the two is launched", good, [said(d) for d in answers.values()])
    j.wait(lambda: len(agents(twin)) == len(good), 60, 1)
    time.sleep(3)
    there = agents(twin)
    folders = [os.path.realpath(s["cwd"]) for s in there]
    j.check("as many agents as launches that were taken", len(there) == len(good), there)
    j.check("and no two of them in one folder", len(set(folders)) == len(folders), folders)
    worked = os.path.join(os.path.realpath(quick), ".claude", "worktrees")
    j.check("each in a worktree", all(f.startswith(worked) for f in folders), folders)
    for d in answers.values():
        j.say(said(d).strip()[:400])


if __name__ == "__main__":
    J.main("under-way", run, description=__doc__)
