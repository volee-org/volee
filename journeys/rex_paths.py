"""The main paths in Rex: volee and the agents in Rex panes, 80x24, nothing but the keyboard.

Four real haiku sessions, each in a Rex session `rc-test-journey-<id>-...` of its own, and volee
in another one. A permission is answered with `y` (the command runs), a question is answered
with a number and `↵` (the agent's tool result carries the choice), a finished work is opened
(`o`) and merged (`m`, `y`) into main with only a file under trials/, and `X` then `y` ends an
agent in its Rex pane (its process ends, its worktree and branch stay). Every rex command names
its session and its pane; no other session or pane is read or written. Proved by the
transcripts, git, process ids and `claude agents`, never by what an agent says.

    python3 journeys/rex_paths.py
"""
import os
import re
import time

import journey as J
import livekit as K

ASK = ("Use the AskUserQuestion tool exactly once, with one question \"Which fruit?\" "
       "(header \"Fruit\"), single choice, and exactly these three options: Apple, Banana, "
       "Cherry. Do nothing else, whatever the answer.")
PERMISSION = ("Use the Bash tool to run exactly this command, once: touch trials/{} . "
              "Do nothing else, whatever the result.")
WORK = ("Create the file trials/{name} containing exactly one line: first. Then run "
        "`git add trials/{name}` and `git commit -m \"feat: add the first line\"`. Do nothing "
        "else, whatever the result.")
IDLE = "Reply with exactly one word: ok. Do not use any tool."


def run(j):
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.require("the journey's daemon starts", j.start_daemon())
    git = j.sandbox.git
    touched = j.prefix + "-p.txt"
    done_file = j.prefix + "-w.txt"
    worker = j.prefix + "-w"
    branch = "mission/" + worker

    perm = K.start_agent(j, "perm", rex=True, prompt=PERMISSION.format(touched))
    ui = K.start_ui(j, rex=True)
    j.check("volee runs in a Rex pane of the journey, 80x24",
            ui.session in j.rex_sessions and len(ui.screen().splitlines()) <= 24)
    ui.show("volee in Rex")

    def select(agent):
        K.clear_filter(ui)
        ui.keys("/")
        ui.type(agent.name)
        ui.keys("Enter")
        return ui.sees(agent.name[:14])

    def call(agent, tool, needle):
        return next((c for c in agent.tool_calls(tool) if needle in str(c["input"])), None)

    # ---- a permission, answered with y ---------------------------------------------------
    j.require("volee lists the agent", ui.sees(perm.name[:14], timeout=60))
    j.require("a card shows the request", ui.card("allow", timeout=90))
    j.require("the session is selected", select(perm))
    ui.show("the permission at 80x24")
    waiting = call(perm, "Bash", touched)
    j.check("while the card waits, the command has not run",
            waiting and waiting["result"] is None
            and not os.path.exists(os.path.join(j.sandbox.trials, touched)), waiting)
    time.sleep(1.0)
    ui.keys("y")
    result = j.wait(lambda: (call(perm, "Bash", touched) or {}).get("result") is not None
                    and call(perm, "Bash", touched), 6)
    if not result:
        # When the command is not whole on screen the first y only opens it.
        j.say("the first y opened the command: y again")
        ui.keys("y")
        result = j.wait(lambda: (call(perm, "Bash", touched) or {}).get("result") is not None
                        and call(perm, "Bash", touched), 30)
    j.check("y allows it: the tool result is not a refusal", result and not result["error"],
            result and result["result"][:100])
    j.check("and the command ran", j.wait(
        lambda: os.path.exists(os.path.join(j.sandbox.trials, touched)), 10))
    j.check("the card leaves", ui.lacks("allow once", timeout=10))
    j.require("the agent finishes its turn", K.rest(j, perm))

    # ---- a question, answered ------------------------------------------------------------
    perm.pane.type(ASK, pause=1)
    perm.pane.keys("Enter")
    j.require("the question reaches the agent",
              j.wait(lambda: any("Which fruit?" in text for text in perm.prompts()), 30))
    j.require("it shows as a card", ui.card("Which fruit?", timeout=90))
    j.require("the session is selected", select(perm))
    ui.keys("o")
    j.require("o opens it: the options and Other answer", ui.sees("Apple", "Cherry", "Other"))
    ui.show("the question at 80x24")
    ui.keys("2")
    ui.keys("Enter")
    got = j.wait(lambda: (call(perm, "AskUserQuestion", "Which fruit?") or {}).get("result")
                 is not None and call(perm, "AskUserQuestion", "Which fruit?"), 40)
    j.check("the tool result carries Banana and not Apple",
            got and "Banana" in got["result"] and "Apple" not in got["result"],
            got and got["result"][:160])
    j.check("the card leaves", ui.lacks("Which fruit?", timeout=10))

    # ---- finished work: opened and merged --------------------------------------------------
    work = K.start_agent(j, "w", rex=True, prompt=WORK.format(name=done_file),
                         worktree=worker, allow="Bash(git:*)", mode="acceptEdits")

    def commits():
        return git("log", "--format=%s", "main.." + branch).stdout.splitlines()

    j.require("the worker commits on its own branch", j.wait(commits, 120, 1), commits())
    j.check("one commit, only the file under trials/",
            len(commits()) == 1 and git("diff", "--name-only", "main..." + branch).stdout.split()
            == ["trials/" + done_file])
    j.require("the worker finishes its turn", K.rest(j, work))
    base = git("rev-parse", "main").stdout.strip()
    K.clear_filter(ui)
    ui.keys("3")
    j.require("Messages shows the finished work to read", ui.sees("1 to read", timeout=40))
    ui.keys("q")  # The Tree again: a digit is an answer in Messages.
    j.require("the worker is selected", select(work))
    ui.keys("o")
    j.require("o opens the work: its summary, and where it goes",
              ui.sees("SUMMARY", "mission/" + worker + " → main", "d diff", "m merge",
                      timeout=30))
    ui.show("the work at 80x24")
    # The summary is the agent's own words: its length varies, so scroll until the commits.
    # Stop when the commit line shows UNDER its title: the title can land on the last row with
    # the line itself one row below (a summary whose remainder is 1 mod 5 lines: the gate failed
    # that way on 669ed78, "11 more lines"), and the summary may quote the subject above.
    def commit_in_view():
        screen = ui.screen()
        return "COMMITS" in screen and "feat: add the first line" in screen.split("COMMITS", 1)[1]

    for _ in range(40):
        if commit_in_view():
            break
        ui.keys("j", pause=0.1)
    j.check("j scrolls down to the commits (80x24 shows a few lines)", commit_in_view())
    tip = git("rev-parse", branch).stdout.strip()
    ui.keys("m")
    j.require("m asks for a confirmation", ui.sees("merge", "into main", timeout=15))
    time.sleep(1.0)
    ui.keys("y")
    j.check("the card says merged", ui.sees("merged", timeout=60))
    ui.show("merged")
    now = git("rev-parse", "main").stdout.strip()
    j.check("main moved", now != base)
    j.check("main contains the branch's tip",
            git("merge-base", "--is-ancestor", tip, "main").returncode == 0)
    j.check("main got only the file under trials/",
            git("diff", "--name-only", base, "main").stdout.split() == ["trials/" + done_file])
    ui.keys("Escape")
    ui.keys("1")

    # ---- X on an agent in a Rex pane ---------------------------------------------------------
    bye = K.start_agent(j, "bye", rex=True, prompt=IDLE)
    j.require("it rests", K.rest(j, bye))
    pid = (bye.listed() or {}).get("pid")
    other = (work.listed() or {}).get("pid")
    j.require("Claude Code lists a process for it", pid)
    j.require("it is selected", select(bye))
    ui.keys("Space", "a", "k")
    j.require("X opens a window that names its process", ui.sees("pid", timeout=20))
    found = re.search(r"pid (\d+)", ui.screen())
    j.check("it names the process Claude Code lists", found and int(found.group(1)) == pid,
            found and found.group(1))
    time.sleep(1.2)
    ui.keys("y")
    j.check("y: its process ends", j.wait(lambda: not J.alive(pid), 40))
    j.check("its Rex session goes with its only pane", j.wait(lambda: not bye.pane.runs(), 15))
    j.check("the other agents are untouched", perm.pane.runs() and (not other or J.alive(other)))
    j.check("nothing was typed into it: its transcript has the one prompt",
            len([t for t in bye.prompts() if t.strip()]) == 1, bye.prompts())
    ui.keys("Escape")
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("rex-paths", run, sandbox="alpha", description=__doc__, rex=True)
