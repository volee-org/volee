"""Screens: Messages and Journal show the events of a run, in order, and the cursor follows.

    python3 journeys/screens.py
"""
import os
import re

import common as C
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
    j.require("the interface is up", C.up(ui), ui.screen())
    C.show(ui, "Messages")

    def rows():
        """The requests and the work of the list, as (cursor?, name, what). A line of the list
        has the head of the bird and the name of the agent, then the bust of the bird and what
        it asks. The list is on the left of the window; what was answered is under it, and is
        not one of them."""
        found, under = [], False
        for line in ui.screen().splitlines():
            part = line.partition("║")[2].partition("│")[0]
            if part.strip() == "ANSWERED":
                break
            name = re.match(r"\s+(▌)?\s+\S+\s+[◉◐✓]\s(vj-[0-9a-f]{6}-\w)\b", part)
            if name:
                found.append((bool(name.group(1)), name.group(2), ""))
            elif under:
                what = re.sub(r"^\s*▌?\s+\S+\s+", "", part).strip()
                found[-1] = found[-1][:2] + (what,)
            under = bool(name)
        return found

    def cursor_on(agent):
        return j.wait(lambda: [r for r in rows() if r[0]] == [r for r in rows() if r[1] == agent.name
                                                               and r[0]] != [], 10)

    def go_to(agent):
        """Goes on from the answer just given, then to the line of this agent."""
        if " ↵ Next " in ui.screen():
            ui.keys("Enter")
        for _ in range(4):
            if [r[1] for r in rows() if r[0]] == [agent.name]:
                break
            ui.keys("n", pause=1)
        return cursor_on(agent)

    j.require("the question shows in Messages, one request waits",
              ui.sees("1 to answer", w.name, "Which letter?", timeout=90), ui.screen())
    j.check("one line, the cursor on it", [(c, n) for c, n, _ in rows()] == [(True, w.name)],
            rows())
    x = j.agent("x", X_TASK.format(name=xname))
    j.require("a second line comes: two requests wait",
              ui.sees("2 to answer", x.name, timeout=90), ui.screen())
    j.check("both lines are listed and the cursor stayed on the first agent's question",
            {n for _, n, _ in rows()} == {w.name, x.name} and cursor_on(w), rows())

    # The question is answered: its line leaves, and Enter goes on to what is left.
    j.require("w's question has its answers", ui.sees("1 Alpha", "2 Beta"), ui.screen())
    j.require("the first is chosen, then sent", C.answer(ui, "1"), ui.screen())
    j.check("the question line leaves", j.wait(
        lambda: not any("Which letter?" in what for _, _, what in rows()), 20))
    if " ↵ Next " in ui.screen():
        ui.keys("Enter")
    j.check("Enter goes on to the other line (x's permission)", cursor_on(x), rows())
    got = j.wait(lambda: next((c for c in w.tool_calls("AskUserQuestion") if c["result"]), None), 30)
    j.check("the transcript says w received Alpha", got and "Alpha" in got["result"],
            got and got["result"][:100])

    # x is denied: its line leaves, and Enter goes on to w's permission, which came meanwhile.
    j.require("w asks its permission", ui.sees("2 to answer", timeout=90), ui.screen())
    j.require("x is under the cursor", go_to(x), rows())
    j.require("its command is whole", ui.sees("$ touch trials/" + xname, "2 Deny"), ui.screen())
    j.require("Deny is chosen, then sent", C.answer(ui, "2"), ui.screen())
    j.check("x's line leaves", j.wait(lambda: x.name not in {n for _, n, _ in rows()}, 20))
    if " ↵ Next " in ui.screen():
        ui.keys("Enter")
    j.check("one request waits, and Enter goes on to w's permission",
            ui.sees("1 to answer", "$ mkdir -p trials") and cursor_on(w), rows())
    refused = j.wait(lambda: next((c for c in x.tool_calls("Bash") if c["result"]), None), 30)
    j.check("the transcript says x's command was refused and it never ran",
            refused and refused["error"] and "Denied by the user in volee" in refused["result"]
            and not os.path.exists(os.path.join(j.sandbox.trials, xname)),
            refused and refused["result"][:100])

    # w is allowed, commits and finishes: its work waits to be read.
    j.require("Allow is chosen, then sent", C.answer(ui, "1"), ui.screen())
    j.require("w finishes", j.wait(lambda: w.resting(), 120, 1))
    j.check("nothing waits, and w's finished work is counted to review",
            C.nobody_waits(ui, 30) and ui.sees("1 to review"), ui.screen())
    C.show(ui, "To review")
    j.check("To review has it, in a window of its own", ui.sees("1 to review", "FINISHED"),
            ui.screen())
    branch = "worktree-" + j.prefix + "-w"
    j.check("git agrees: w committed the trial file on its branch",
            j.sandbox.git("diff", "--name-only", "main..." + branch).stdout.split()
            == ["trials/" + wname])

    # The Journal lists what was decided, newest first.
    C.show(ui, "Journal")
    j.require("the Journal lists the three decisions",
              ui.sees("Allowed: mkdir -p trials", "Denied: touch trials/" + xname,
                      'Answered "Which letter?": Alpha'))
    text = ui.screen()
    order = [text.index(t) for t in ('Allowed: mkdir', 'Denied: touch',
                                      'Answered "Which letter?"')]
    j.check("newest first: the permission allowed, the one denied, the question answered",
            order == sorted(order), order)
    newest = next(line for line in text.splitlines() if "Allowed: mkdir" in line)
    j.check("the cursor is on the newest line", "▸" in newest.partition("║")[2], newest.strip()[:80])
    C.show(ui, "Messages")
    j.check("back in Messages the same state shows", ui.sees("1 to review"))
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("screens", run, sandbox="alpha", description=__doc__)
