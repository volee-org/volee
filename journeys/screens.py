"""Screens: Messages and Journal show the events of a run, in order, and the cursor follows.

    python3 journeys/screens.py
"""
import os
import re
import time

import journey as J

W_TASK = ("Do these three things in order, nothing else. 1) Use the AskUserQuestion tool once, "
          "question \"Which letter?\", options Alpha, Beta. 2) Use the Bash tool to run exactly: "
          "mkdir -p trials && touch trials/{name} . 3) Run `git add trials/{name}` then "
          "`git commit -m \"feat: add the trial file\"`.")
X_TASK = "Use the Bash tool to run exactly: touch trials/{name} . Nothing else, whatever the result."


def run(j):
    j.config()
    j.require("the journey's daemon starts", j.start_daemon())
    wname, xname = j.prefix + "-w.txt", j.prefix + "-x.txt"
    w = j.agent("w", W_TASK.format(name=wname), extra=["-w", j.prefix + "-w", "--allowedTools",
                                                        "Bash(git:*)"])
    ui = j.interface()
    j.require("the interface is up", ui.sees("daemon ok"))
    ui.keys("3")

    def rows():
        """The lines of the Messages list, as (cursor?, name, what): the view only."""
        found = []
        for line in ui.screen().splitlines():
            part = line.split("┃")[1:2]
            match = re.match(r"\s*(▸)?\s*(vj-[0-9a-f]{6}-\w)\s+\S+ \S+\s+\S+\s+(.*?)\s*$",
                             part[0]) if part else None
            if match:
                found.append((bool(match.group(1)), match.group(2), match.group(3)))
        return found

    def cursor_on(agent):
        return j.wait(lambda: [r for r in rows() if r[0]] == [r for r in rows() if r[1] == agent.name
                                                               and r[0]] != [], 10)

    j.require("the question shows in Messages, under WAITING FOR YOU · 1",
              ui.sees("WAITING FOR YOU · 1", w.name, "Which letter?", timeout=90))
    j.check("one line, the cursor on it", [(c, n) for c, n, _ in rows()] == [(True, w.name)],
            rows())
    x = j.agent("x", X_TASK.format(name=xname))
    j.require("a second line comes: WAITING FOR YOU · 2",
              ui.sees("WAITING FOR YOU · 2", x.name, "touch trials/" + xname, timeout=90))
    j.check("both lines are listed and the cursor stayed on the first agent's question",
            {n for _, n, _ in rows()} == {w.name, x.name} and cursor_on(w), rows())

    # The question is answered: its line leaves, the cursor follows to what is left.
    ui.keys("o")
    j.require("o opens w's question", ui.sees("Alpha", "Beta", "Other answer"))
    ui.keys("1")
    ui.keys("Enter")
    j.check("the question line leaves", j.wait(
        lambda: not any("Which letter?" in what for _, _, what in rows()), 20))
    j.check("the cursor follows to the other line (x's permission)", cursor_on(x), rows())
    got = j.wait(lambda: next((c for c in w.tool_calls("AskUserQuestion") if c["result"]), None), 30)
    j.check("the transcript says w received Alpha", got and "Alpha" in got["result"],
            got and got["result"][:100])

    # x is denied: its line leaves and w's permission, which comes next, is under the cursor.
    j.require("w asks its permission", ui.sees("mkdir -p trials", timeout=90))
    j.require("x is under the cursor", cursor_on(x), rows())
    time.sleep(1)  # The cursor moved by itself: `o` waits for half a second after that.
    ui.keys("o")
    j.require("o opens x's command", ui.sees("touch trials/" + xname, "BASH"))
    time.sleep(1.2)
    ui.keys("n")
    j.check("x's line leaves", j.wait(lambda: x.name not in {n for _, n, _ in rows()}, 20))
    j.check("WAITING FOR YOU · 1 and the cursor is on w's permission",
            ui.sees("WAITING FOR YOU · 1") and cursor_on(w), rows())
    refused = j.wait(lambda: next((c for c in x.tool_calls("Bash") if c["result"]), None), 30)
    j.check("the transcript says x's command was refused and it never ran",
            refused and refused["error"] and "Denied by the user in volee" in refused["result"]
            and not os.path.exists(os.path.join(j.sandbox.trials, xname)),
            refused and refused["result"][:100])

    # w is allowed, commits and finishes: its work waits to be read.
    time.sleep(1)  # The cursor moved by itself again.
    ui.keys("o")
    time.sleep(1.2)
    ui.keys("y")
    j.require("w finishes", j.wait(lambda: w.resting(), 120, 1))
    j.check("Messages: nothing waits, w's finished work is to read",
            ui.sees("WAITING FOR YOU · 0", "TO READ · 1", "↑1", timeout=30), rows())
    branch = "worktree-" + j.prefix + "-w"
    j.check("git agrees: w committed the trial file on its branch",
            j.sandbox.git("diff", "--name-only", "main..." + branch).stdout.split()
            == ["trials/" + wname])

    # The Journal lists what was decided, newest first.
    ui.keys("4")
    j.require("the Journal lists the three decisions",
              ui.sees("Allowed: mkdir -p trials", "Denied: touch trials/" + xname,
                      'Answered "Which letter?": Alpha'))
    text = ui.screen()
    order = [text.index(t) for t in ('Allowed: mkdir', 'Denied: touch',
                                      'Answered "Which letter?"')]
    j.check("newest first: the permission allowed, the one denied, the question answered",
            order == sorted(order), order)
    newest = next(line for line in text.splitlines() if "Allowed: mkdir" in line and "┃" in line)
    j.check("the cursor is on the newest line", "▸" in newest, newest.strip()[:80])
    ui.keys("3")
    j.check("back in Messages the same state shows", ui.sees("TO READ · 1"))
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("screens", run, sandbox="alpha", description=__doc__)
