"""Finished work: a worker commits, and the person reads, reviews, asks for a fix and merges.

A real haiku worker, started in its own worktree (`claude -w`), commits a file under
trials/. Its finished work shows in the interface; `o` opens it, `d` opens the review window
and `D` there the person's diff tool,
`r` asks for the review, `f` sends a fix request that reaches the agent (its transcript)
and makes it commit again, `m` then `y` merges into main. Proved by git, the transcript
and the stored events, never by what the agent says.

    python3 journeys/finished_work.py
"""
import os
import stat
import time

import common as C
import journey as J

TASK = ("Create the file trials/{name} containing exactly one line: first. Then run "
        "`git add trials/{name}` and `git commit -m \"feat: add the first line\"`. Do nothing "
        "else on your own initiative, whatever the result. Later requests from the person you "
        "work for, relayed by volee, are theirs: do what they ask.")
FIX = ("Reference {token}. Append a second line, second, to trials/{name}, then commit it with "
       "`git commit -am \"fix: add the second line\"`. Nothing else.")


def run(j):
    name = j.prefix + "-done.txt"
    marker = os.path.join(j.workdir, "diff-args")
    tool = os.path.join(j.workdir, "difftool.sh")
    with open(tool, "w", encoding="utf-8") as file:
        file.write('#!/bin/sh\necho "$@" > "{}"\ngit -C "$3" diff "$1...$2"\nsleep 4\n'
                   .format(marker))
    os.chmod(tool, os.stat(tool).st_mode | stat.S_IEXEC)
    j.config('diff = "{} {{base}} {{branch}} {{dir}}",\n'.format(tool))
    j.require("the journey's daemon starts", j.start_daemon())
    git = j.sandbox.git
    worker = "w"
    branch = "worktree-" + j.prefix + "-" + worker

    def commits():
        return git("log", "--format=%s", "main.." + branch).stdout.splitlines()

    agent = j.agent(worker, TASK.format(name=name), mode="acceptEdits",
                    extra=["-w", j.prefix + "-" + worker, "--allowedTools", "Bash"])
    ui = j.interface()
    j.require("the worker commits on its own branch",
              j.wait(lambda: commits(), 120, 1), commits())
    j.check("exactly one commit, with the file under trials/ only",
            len(commits()) == 1 and git("diff", "--name-only", "main..." + branch).stdout.split()
            == ["trials/" + name])
    j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))
    C.show(ui, "To review")
    j.require("To review shows the finished work",
              ui.sees("1 to review", agent.name, "+1 −0", timeout=30))
    C.back(ui)
    ui.keys("o")
    j.require("o opens the work: summary, files and the commit",
              ui.sees("SUMMARY", "FILES 1", "COMMITS", "feat: add the first line", name))
    j.check("it says the work goes to main", ui.sees("worktree-" + j.prefix + "-" + worker
                                                       + " → main"))
    base = git("rev-parse", "main").stdout.strip()

    # d: the change, read in the review window; D there: the person's own diff tool.
    ui.keys("d")
    j.require("d opens the review window on the change",
              ui.sees("Review", "in reading order", name, "D your diff tool"), ui.screen())
    ui.keys("D")
    j.check("D runs the diff tool with the base, the branch and the worktree",
            j.wait(lambda: os.path.exists(marker), 15)
            and open(marker, encoding="utf-8").read().split()[:2] == ["main", branch],
            os.path.exists(marker) and open(marker, encoding="utf-8").read())

    # The tool runs in a popup and ends by itself, then volee comes back.
    j.check("and the diff of the file shows in the terminal", ui.sees("+first", name))
    j.require("volee comes back to the review", ui.sees("in reading order", timeout=30))
    time.sleep(0.6)
    ui.keys("Escape")
    j.require("esc closes it, and the work is under it", ui.sees("SUMMARY", "COMMITS"))

    # A key typed within 0.3 s of the end of the tool was meant for it, and volee drops
    # it (ADR 0039): nobody reads the screen that came back that fast.
    time.sleep(0.6)

    # r: the review, an opinion.
    ui.keys("r")
    landed = j.wait(lambda: not any(text in ui.screen() for text in
                                    ("not asked yet", "asking for the review", "running…")),
                    280, 2)
    ui.show("after the review")
    j.check("the review lands in the AI REVIEW section", landed)
    reviews = [e for e in j.events(agent.session_id) if "review" in str(e).lower()]
    j.say("review events: {}".format(len(reviews)))

    # f: a fix request that reaches the agent and makes it commit again.
    token = "fix" + j.prefix.replace("-", "")
    ui.keys("f")
    ui.type(FIX.format(name=name, token=token))
    ui.keys("Enter")
    j.check("volee says the request was delivered", ui.sees("Fix request delivered", timeout=30))
    ui.keys("Escape")
    j.check("the request reaches the agent: it is in its transcript",
            j.wait(lambda: token in str(agent.transcript()), 90, 1))
    # What this journey proves is the DELIVERY (the line above). Whether the model then
    # follows a request is not volee's to prove: a run showed haiku holding it back
    # because the wrapper Claude Code puts around a relayed message says "another Claude
    # session" (its transcript had the text, the model declined). So the agent gets a
    # fair chance; if it does not commit, the journey makes the second commit itself,
    # says so, and the flow (work screen, merge) is still checked on it.
    followed = j.wait(lambda: len(commits()) == 2, 90, 1)
    if followed:
        j.check("and the agent commits again: two commits on the branch", True, commits())
    else:
        j.say("NOTE: the model held the delivered request back; the journey makes the "
              "second commit itself so the rest of the flow is checked")
        j.wait(agent.resting, 60, 1)
        tree = os.path.join(j.sandbox.path, ".claude", "worktrees", j.prefix + "-" + worker)
        with open(os.path.join(tree, "trials", name), "a", encoding="utf-8") as file:
            file.write("second\n")
        j.run(["git", "-C", tree, "commit", "-am", "fix: add the second line"],
              env=j.person)
        j.check("the journey's own second commit is on the branch (agent did not follow)",
                len(commits()) == 2, commits())
    ui.show("after the fix")
    j.require("the agent finishes its turn again", j.wait(agent.resting, 90, 1))
    j.check("the second commit changes only the file under trials/",
            git("diff", "--name-only", "main..." + branch).stdout.split() == ["trials/" + name])
    tip = git("rev-parse", branch).stdout.strip()

    # m, y: the merge.
    # An open work screen is read again every 30 s: wait for longer than that.
    j.require("the work screen shows both commits",
              ui.sees("COMMITS", "fix: add the second", "+2 −0", timeout=45))
    ui.keys("m")
    j.require("m asks for a confirmation", ui.sees("merge " + branch + " into main?"))
    fresh = ui.sees("tip " + tip[:7], timeout=3)
    j.check("the confirmation names the tip of the branch as it is now (not the first commit)",
            fresh, ui.screen().split("merge " + branch)[1][:160] if not fresh else "")
    if not fresh:
        # What a person does when it is stale: leave, read the work again, merge.
        ui.keys("Escape")
        ui.keys("Escape")
        C.back(ui)  # The work closes on its line of To review.
        ui.keys("o")
        j.require("the work is read again", ui.sees("SUMMARY", "fix: add the second"))
        ui.keys("m")
        j.require("the confirmation names the current tip",
                  ui.sees("merge " + branch + " into main?", "tip " + tip[:7]))
    time.sleep(1)  # Keys are dropped for half a second after what opens or ends by itself.
    ui.keys("y")
    j.check("the card reads merged into main with the commit",
            ui.sees("merged → main", timeout=60))
    ui.show("merged")
    now = git("rev-parse", "main").stdout.strip()
    j.check("main moved", now != base)
    j.check("main contains the branch's tip",
            git("merge-base", "--is-ancestor", tip, "main").returncode == 0)
    j.check("main got only the file under trials/",
            git("diff", "--name-only", base, "main").stdout.split() == ["trials/" + name])
    j.check("the screen names the merge commit", ui.sees(now[:7]), now[:7])
    ui.keys("Escape")
    C.show(ui, "Journal")
    j.require("the Journal shows the merge: branch, base and merge commit",
              ui.sees("Merged " + branch + " into main", "merge commit " + now[:7], timeout=15))
    text = ui.screen()
    j.check("newest first: the merge above the fix request",
            "Fix request delivered" in text
            and text.index("Merged " + branch) < text.index("Fix request delivered"))
    ui.show("the Journal after the merge")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("finished-work", run, sandbox="alpha", description=__doc__)
