"""One branch for a mission: two real workers share it, and nothing is lost (ADR 0050).

A lead (haiku) starts a mission in one repository, whose coordinator launches two workers on
two lines of the same file. The first works in the worktree of the mission, on
`mission/<name>`; it changes its line, runs its "tests" for a minute, then commits. The second
gets a worktree beside it, changes the line below meanwhile, and delivers with `volee deliver`,
settling the conflict of whoever is second. volee tells both, once, that the other changes the
same file. Both lines end up on the one branch, with one commit each and no merge commit. The
coordinator releases its workers: both leave the list, and the second's worktree and branch go.
The person reads the work on the coordinator, merges it and closes the mission by keyboard: no
worktree and no branch is left. Before that, the coordinator and a third worker, at rest in the
worktree of the mission, are cut and resumed there; the released ones are not proposed (ADR
0052). A message starts a released one again only while nobody has its place. Proved by git, the disk and the Journal, never by an agent's
words.

    python3 journeys/mission_branch.py
"""
import os
import sqlite3
import time

import common as C
import journey as J
from common import REST, launch, listed, new_lead, say_done, state
from resume import cut, running, to_resume


def journal(j, kind):
    """The Journal's lines of a kind, the oldest first."""
    database = os.path.join(j.state_dir, "volee.db")
    store = sqlite3.connect("file:" + database + "?mode=ro", uri=True, timeout=5)
    try:
        lines = store.execute("SELECT message FROM journal WHERE kind = ? ORDER BY id", (kind,))
        return [message for (message,) in lines]
    finally:
        store.close()


def answer(j, name, words):
    """The person answers what `name` asks them, and it takes the answer. Returns what volee said."""
    for count in range(1, 5):  # One answer per question of the dialog.
        told = j.volee("answer", name, *[words] * count)
        if told.returncode == 0:
            break
    said = (told.stdout + told.stderr).strip()[:300]
    j.say("the coordinator asked, and is answered: " + said)
    j.wait(lambda: state(listed(j).get(name)) != "needs-input", 30)
    return said


def run(j):
    sandbox, git = j.sandbox.path, j.sandbox.git
    lead, mission = j.prefix + "-boss", j.prefix + "-m"
    one, two = j.prefix + "-one", j.prefix + "-two"
    branch = "mission/" + mission
    common = "trials/{}.txt".format(j.prefix)
    shared = os.path.join(sandbox, ".claude", "worktrees", mission)
    beside = os.path.join(sandbox, ".claude", "worktrees", two)
    before = set(j.sandbox.read_branches())
    os.makedirs(os.path.join(sandbox, "trials"), exist_ok=True)
    J.write_text(os.path.join(sandbox, common), "first: ?\nsecond: ?\n")
    git("add", common)
    git("commit", "-m", "chore: a file two workers change")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))
    clean = git("status", "--porcelain").stdout
    # The coordinator reads its objective in a file: two tasks do not fit in one command.
    goal = os.path.join(j.workdir, "goal.md")
    J.write_text(goal, (
        "Two workers on this repository, launched right after each other, in this order.\n"
        "- {one}: in {file}, change the line `first: ?` to `first: one`. Then run the tests, "
        "which are the command `sleep 60`, in the foreground. Then commit with the message "
        "`feat: first`. Nothing else.\n"
        "- {two}: in {file}, change the line `second: ?` to `second: two`. Commit with the message "
        "`feat: second`, deliver it, and settle the conflict if there is one: both lines must "
        "stay. If the delivery is refused because {one} is changing the file, wait with `sleep 30` "
        "and try again, up to eight times. Nothing else.\n"
        "Then follow your own instructions until both are done, and tell the lead.\n"
        ).format(one=one, two=two, file=common))
    task = ('Run exactly this one shell command, then stop and do nothing else: {} launch mission '
            '{} "Read the file {} and do what it says." --repo {} --model haiku --effort low '
            '--worker-model haiku --worker-effort low'
            ).format(j.binary, mission, goal, sandbox)
    new_lead(j, ui, lead, task)
    launch(j, ui, lead)

    def agents():
        found = listed(j)
        return found if all(n in found for n in (lead, mission, one, two)) else None
    found = j.wait(agents, 300, 2)
    j.require("volee lists the lead, the coordinator and both workers", found, sorted(listed(j)))
    for name in (mission, one, two):
        j.ids.append(found[name]["session_id"])
    j._write_allowed()

    # ---- the places ---------------------------------------------------------------------
    j.require("the worktree of the mission is on its branch", j.wait(
        lambda: os.path.isdir(shared)
        and git("-C", shared, "branch", "--show-current").stdout.strip() == branch, 30))
    j.check("the second worker has one beside it", j.wait(lambda: os.path.isdir(beside), 60))
    j.check("the first has none of its own",
            not os.path.exists(os.path.join(sandbox, ".claude", "worktrees", one)))
    j.check("both are shown on the branch of the mission", j.wait(
        lambda: all((listed(j).get(n) or {}).get("branch") == branch for n in (one, two)), 60),
        {n: (listed(j).get(n) or {}).get("branch") for n in (one, two)})
    for cols, rows in ((80, 24), (100, 30), (190, 50), (200, 50)):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        time.sleep(1)
        ui.show("the mission and its two workers, {}x{}".format(cols, rows))

    # ---- the work -----------------------------------------------------------------------
    def subjects():
        return git("log", "--format=%s", "main.." + branch).stdout.split("\n")[:-1]
    j.require("both commits are on the branch of the mission", j.wait(
        lambda: sorted(subjects()) == ["feat: first", "feat: second"], 600, 3), subjects())
    text = git("show", branch + ":" + common).stdout
    j.check("with both lines, and nothing lost", text == "first: one\nsecond: two\n", text)
    j.check("without a merge commit",
            git("rev-list", "--merges", "main.." + branch).stdout == "")
    said = journal(j, "same file")
    j.check("both were told, once, that the other changes the same file",
            len(said) == 1 and common in said[0], said)
    j.check("the second delivered through volee", journal(j, "deliver"), journal(j, "deliver"))

    # ---- the workers are done ------------------------------------------------------------
    j.require("the coordinator released both workers", j.wait(
        lambda: len(journal(j, "release")) == 2, 420, 3), journal(j, "release"))
    j.require("the second's worktree and branch are gone", j.wait(
        lambda: not os.path.exists(beside)
        and "worktree-" + two not in j.sandbox.read_branches(), 60),
        sorted(j.sandbox.read_branches()))
    j.check("and both left the list", j.wait(
        lambda: not {one, two} & set(listed(j)), 60), sorted(listed(j)))
    j.check("the worktree of the mission stays, clean, with both lines",
            git("-C", shared, "status", "--porcelain").stdout == ""
            and (J.read_text(os.path.join(shared, common)) or "").strip() == text.strip())
    j.check("the only branch made is the mission's",
            set(j.sandbox.read_branches()) - before == {branch}, sorted(j.sandbox.read_branches()))
    # It may ask the person to merge, which they do from the screen: they say so.
    for _ in range(3):
        now = j.wait(lambda: (lambda s: s if s in REST + ("needs-input",) else None)(
            state(listed(j).get(mission))), 240, 2)
        if now != "needs-input":
            break
        answer(j, mission, "I merge and close it myself. End your turn, ask nothing else.")
    j.require("the coordinator rests", state(listed(j).get(mission)) in REST, listed(j).get(mission))
    for cols, rows in ((80, 24), (100, 30), (190, 50)):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        C.back(ui)
        j.check("the mission is readable at {}x{}".format(cols, rows), ui.sees(mission), ui.screen())
        ui.show("the Tree, {}x{}".format(cols, rows))
        C.show(ui, "Worktrees")
        j.check("its one branch too", ui.sees(branch[:20]), ui.screen())
        ui.show("Worktrees, {}x{}".format(cols, rows))
        C.back(ui)
    j.tmux("resize-window", "-t", ui.window, "-x", "200", "-y", "50")
    time.sleep(1)

    # ---- a message to a released worker ----------------------------------------------------
    sent = j.volee("tell", two, "Reply with the single word sorb.")
    j.check("a message to the worker whose worktree is gone is refused", sent.returncode != 0
            and "no longer exists" in sent.stdout + sent.stderr, sent.stdout + sent.stderr)
    sent = j.volee("tell", one, "Reply with the single word sorb.", "--wait", "90")
    j.check("the other is started again: nobody has its place", sent.returncode == 0
            and len(running(j, found[one]["session_id"])) == 1, sent.stdout + sent.stderr)
    j.require("it rests", j.wait(
        lambda: state(listed(j).get(one)) in REST, 120, 1), listed(j).get(one))
    j.check("on the branch of the mission", listed(j)[one].get("branch") == branch, listed(j)[one])
    done = j.volee("release", one)
    j.require("the person releases it again", done.returncode == 0 and j.wait(
        lambda: one not in listed(j), 60), done.stdout + done.stderr)

    # ---- a cut, and the resume ------------------------------------------------------------
    three = j.prefix + "-three"
    done = j.volee("launch", "worker", sandbox, three, "Reply with the single word ready.",
                   "--mission", mission, "--model", "haiku", "--effort", "low")
    j.require("a third worker is launched", done.returncode == 0, done.stdout + done.stderr)
    j.require("it rests in the worktree of the mission", j.wait(
        lambda: state(listed(j).get(three)) in REST, 120, 1), listed(j).get(three))
    sent = j.volee("tell", one, "Reply with the single word sorb.")
    j.check("the released one is not started again beside it", sent.returncode != 0
            and three + " works in its directory" in sent.stdout + sent.stderr
            and not running(j, found[one]["session_id"]), sent.stdout + sent.stderr)
    met = {name: listed(j)[name]["session_id"] for name in (mission, three)}
    j.ids.append(met[three])
    j._write_allowed()
    cut(j, met.values())
    j.require("both are to resume, and no released worker is", j.wait(
        lambda: set(to_resume(j)) == set(met), 60, 1), to_resume(j))
    j.check("the worker in its place", to_resume(j)[three]["cwd"] == shared, to_resume(j)[three])
    done = j.volee("resume", "--all", "--yes")
    j.require("both are resumed", done.returncode == 0, done.stdout + done.stderr)
    j.check("on their own conversation, once each", j.wait(
        lambda: all(len(running(j, session)) == 1 for session in met.values()), 60, 1),
        [running(j, session) for session in met.values()])
    j.check("the worker is on the branch of the mission", j.wait(
        lambda: (listed(j).get(three) or {}).get("branch") == branch, 60), listed(j).get(three))
    j.check("nothing was made beside it", not os.path.exists(
        os.path.join(sandbox, ".claude", "worktrees", three)))
    # The report of the last worker wakes the coordinator: they rest once that turn ended too.
    # Its coordinator may have released the worker: it is then in no list.
    # It may ask the person what to do with that worker, which has no task left: they answer.
    rest, asked = C.Rest(j, [mission], []), []

    def rests():
        if state(listed(j).get(mission)) == "needs-input" and len(asked) < 3:
            asked.append(answer(j, mission, "Leave it as it is. End your turn, ask nothing else."))
        return rest()
    j.require("the coordinator rests", j.wait(rests, 300, 1), rest.seen)
    say_done(j, mission)

    # ---- the person reads, merges and closes ---------------------------------------------
    j.require("the mission is selected", C.find(ui, mission), ui.screen())
    # The last words of the coordinator may read as a wait: the person says that it is none.
    if ui.sees("x not waiting", timeout=3):
        j.say("WAIT GUESSED: volee read a wait in the last words of the coordinator; x puts it aside")
        ui.show("the wait volee guessed")
        time.sleep(1)
        ui.keys("x")
        j.check("x puts the guessed wait aside", ui.lacks("x not waiting"), ui.screen()[:3000])
    ui.keys("o")
    j.require("the finished work of the mission opens on its coordinator",
              ui.sees("COMMITS", "feat: first", timeout=30), ui.screen()[:3000])
    ui.show("the work of the mission")
    ui.keys("m")
    j.require("m asks to merge the branch of the mission",
              ui.sees("merge " + branch + " into main?", timeout=60), ui.screen()[:3000])
    time.sleep(1)
    ui.keys("y")
    j.require("main has both commits", j.wait(
        lambda: git("merge-base", "--is-ancestor", branch, "main").returncode == 0, 60),
        ui.screen()[:3000])
    ui.keys("Escape", "Escape")
    time.sleep(1)
    C.back(ui)  # The work was opened in To review: the tree is under it.
    # A worker's report may have woken the coordinator: a mission at work is not closed.
    j.require("the mission rests", j.wait(lambda: all(
        state(row) in REST for name, row in listed(j).items() if name in met), 240, 2), listed(j))
    ui.keys("Space", "a", "c")
    j.require("`space a c` offers to close the mission",
              ui.sees("Would remove the worktree of: " + mission + ".", timeout=60), ui.screen()[:3000])
    ui.show("the close")
    time.sleep(1)
    ui.keys("Enter")
    j.check("the mission is closed, and no worktree is left", j.wait(
        lambda: not os.path.exists(shared), 90), ui.screen()[:3000])
    j.check("nor any branch of it", j.wait(
        lambda: set(j.sandbox.read_branches()) == before, 30), sorted(j.sandbox.read_branches()))
    listing = git("worktree", "list").stdout
    j.check("git lists the main checkout only", len(listing.splitlines()) == 1, listing)
    j.check("main has both lines", git("show", "main:" + common).stdout == text)
    now = git("status", "--porcelain").stdout
    j.check("and the main checkout is as clean as before", now == clean, now)
    ui.show("what the close did")


if __name__ == "__main__":
    J.main("mission-branch", run, sandbox="gamma", description=__doc__)
