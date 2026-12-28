"""A launch under way is not released, not closed, and shares its folder with nobody (ADR 0061).

A project of the run's own, whose preparation lasts. While it is prepared, `volee release` and
`volee mission close` are refused and say why; once the agent (haiku) is there and rests, both go
through. A preparation that the person stopped is given up, its mission is closed, and no agent
starts after that. In a second project, with no preparation, an agent is released right after it
was launched: refused until it is seen. Then two launches of one name are typed at once in its
mission: two agents never have one worktree. What is said to be released or closed never runs.
A worker at rest whose work is delivered is not released either while the person did not give the
opinion it asked for (ADR 0072): once they answered it in Messages and the answer reached it, or
once it took it back with `volee feedback --over`, it is.
Proved by Claude Code's own list, the folders of the sessions, the transcripts and the disk.

    python3 journeys/under_way.py
"""
import json
import os
import threading
import time

import common as C
import journey as J
from common import REST, card, listed, state

LASTS = 25
OPINION = "Which cover do you prefer?"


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

    # Nothing to greet: a model greeted back, asked what to do, and waited for the person.
    ready = "Reply with the single word ready. Use no tool, ask nothing, and end your turn."

    def launch(repo, name, *more, task=ready):
        return j.volee("launch", "worker", repo, name, task,
                       "--model", "haiku", "--effort", "low", *more)

    def script(name, *lines):
        """The task of running `lines`, in a file: a small model copies its name as it is."""
        path = os.path.join(j.workdir, name + ".sh")
        J.write_text(path, "\n".join(("set -e",) + lines) + "\n")
        return ("Run exactly this one Bash command, in the foreground with a timeout of 600000 ms, "
                "then end your turn: sh {} . When a message comes later, reply with the single "
                "word heard: launch nothing, ask nothing.").format(path)

    def opinions(name):
        """The subjects `name` would like the person's opinion on, as `volee ls` says."""
        return [one.get("about") for one in (listed(j).get(name) or {}).get("opinions_asked", [])]

    def let_go(name):
        """Whether the person releases `name`, which may still say that its action is done."""
        last = [None]

        def once():
            last[0] = j.volee("release", name)
            return last[0].returncode == 0
        gone = j.wait(once, 120, 3) and j.wait(lambda: not agents(name), 30, 1)
        return gone, said(last[0])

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
    # Two workers that ask for an opinion, read at the end: they work while nothing must happen.
    asks, takes = j.prefix + "-asks", j.prefix + "-takes"
    go, feedback = os.path.join(j.workdir, "go-over"), "'{}' feedback ".format(j.command)
    done = launch(quick, asks, task=script(
        asks, "echo ok > cover.txt", "git add cover.txt",
        "git -c user.name=journey -c user.email=journey@example.org commit -q -m 'feat: add a cover'",
        feedback + "'{}' --answer 'The oak' --answer 'The birch' --about cover".format(OPINION)))
    j.require("a worker that will ask for an opinion is launched", done.returncode == 0, said(done))
    done = launch(quick, takes, task=script(
        takes, feedback + "'Is the title too long?' --about title",
        "until [ -f '{}' ]; do sleep 1; done".format(go), feedback + "--over --about title"))
    j.require("so is one that will take it back", done.returncode == 0, said(done))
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

    # ---- an opinion taken back ----------------------------------------------------------------
    j.require("a worker asked for an opinion", j.wait(lambda: opinions(takes) == ["title"], 120, 1),
              listed(j).get(takes))
    no = j.volee("release", takes)
    j.check("it is not released", no.returncode != 0 and "nothing was ended" in said(no), said(no))
    J.write_text(go, "")
    j.require("it takes it back", j.wait(lambda: opinions(takes) == [], 60, 1), listed(j).get(takes))
    j.require("it rests", rests(takes), listed(j).get(takes))
    gone, words = let_go(takes)
    j.check("once it took it back, it is released", gone and "Released" in words, words)

    # ---- an opinion nobody gave yet -----------------------------------------------------------
    j.require("another one asked, and rests", j.wait(lambda: opinions(asks) == ["cover"], 120, 1)
              and rests(asks), listed(j).get(asks))
    folder, branch = (listed(j)[asks].get(key) for key in ("cwd", "branch"))
    log = j.run(["git", "-C", quick, "log", "--format=%s", "main.." + str(branch)]).stdout
    j.require("its work is on the branch of its mission",
              branch == "mission/" + asks and log.split("\n")[0] == "feat: add a cover", (branch, log))
    # It may be at work for a moment, to say that its action is done: the opinion holds it at rest.
    no = j.wait(lambda: (lambda d: d if "asked for an opinion" in said(d) else None)(
        j.volee("release", asks)), 60, 2)
    j.require("it is not released, and volee says that the person's opinion is missing",
              no and no.returncode != 0 and "about `cover`" in said(no)
              and "nothing was ended" in said(no) and "Released" not in no.stdout,
              said(no) if no else said(j.volee("release", asks)))
    j.say(said(no).strip())
    time.sleep(5)
    j.check("its agent runs on, its worktree and what it asked are there",
            len(agents(asks)) == 1 and os.path.isfile(os.path.join(folder, "cover.txt"))
            and opinions(asks) == ["cover"], (agents(asks), folder, opinions(asks)))
    worker = J.Agent(j, asks, agents(asks)[0]["sessionId"], None)
    C.show(ui, "Messages")
    for _ in range(8):  # Another one may wait for the person: it comes first.
        if ui.sees(OPINION, "The oak", timeout=3):
            break
        ui.keys("Enter" if " ↵ Next " in ui.screen() else "n")
    j.require("Messages shows what it asks", ui.sees(OPINION, "The oak", "The birch"), ui.screen())
    ui.show("the opinion")
    j.require("the person answers it", C.answer(ui, "1"), ui.screen())

    def told():
        lines = [json.dumps(entry, ensure_ascii=False) for entry in worker.transcript()]
        return any("Their answer to the opinion you asked for" in line and "The oak" in line
                   for line in lines)
    j.require("the answer reaches the worker", j.wait(told, 90, 1), worker.prompts()[-2:])
    j.check("and nothing is asked any more", j.wait(lambda: opinions(asks) == [], 20, 1), opinions(asks))
    j.require("it rests", rests(asks), listed(j).get(asks))
    gone, words = let_go(asks)
    j.check("then it is released", gone and "Released" in words, words)
    time.sleep(5)
    j.check("and nothing starts it again", not agents(asks), agents(asks))
    kept = j.run(["git", "-C", quick, "show", "mission/" + asks + ":cover.txt"]).stdout
    j.check("its work is still on the branch of its mission", kept == "ok\n", kept)


if __name__ == "__main__":
    J.main("under-way", run, description=__doc__)
