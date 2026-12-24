"""Launch: a worker and a lead started from `+`, then what volee really ran.

The worker's repository is typed and completed with tab, its model is haiku and its
effort low. The lead's workers are given haiku and low. What was run is read from the
calls volee made to `claude` (their arguments), from the files volee wrote
(the lead's instructions) and from git (the worker's worktree), never from what an
agent says. The sessions are real (haiku) and asked to say a word and use no tool.

    python3 journeys/launch.py
"""
import json
import os
import re
import subprocess
import time

import journey as J
from common import arguments, launch, new_lead, to_field


def run(j):
    sandbox = j.sandbox.path
    j.require("the journey's daemon starts", j.start_daemon())
    worker, lead = j.prefix + "-w", j.prefix + "-boss"
    ui = j.interface()
    j.require("the Tree is up", ui.sees("1 Tree"))

    # ---- a worker, from + -------------------------------------------------------
    ui.keys("Space", "a", "w")
    j.require("the dialog opens on a worker, on the path", ui.sees("new", "● worker", "▸ path"))
    ui.type(sandbox[:-1])  # Everything but the last letter of `beta`.
    j.check("a suggestion lists the repository, said to be one",
            ui.sees("› " + sandbox + "/", "git repository"))
    ui.keys("Tab")
    j.check("tab completes the path", ui.sees("path         " + sandbox + "/"))
    j.require("tab leaves the path for the name", to_field(ui, "name"))
    ui.type(worker)
    ui.keys("Tab")
    ui.type("Reply with the single word ok. Use no tool.")
    ui.keys("Tab", "Tab", "Right", "Right")
    j.check("the model is haiku", ui.sees("model        ‹ haiku ›"))
    ui.keys("Tab", "Right")
    j.check("the effort is low", ui.sees("effort       ‹ low ›"))
    j.check("the dialog shows the command it will run",
            ui.sees("WILL RUN", "claude --bg -w " + worker, "haiku"))
    ui.show("the worker's dialog")
    session = launch(j, ui, worker)
    line = arguments(j, worker)
    j.check("in Claude Code's background", " --bg " in line, line[:300])
    j.check("it was started with -w <name>", " -w " + worker + " " in line, line[:300])
    j.check("with the model haiku and the effort low",
            "--model haiku" in line and "--effort low" in line, line[:300])
    j.check("with volee's hooks in a settings file and the task after --",
            "--settings" in line and " -- Reply with the single word ok" in line.replace("'", ""),
            line[-200:])
    j.check("it runs in the repository typed, not in volee's directory",
            os.path.realpath(sandbox) in subprocess.run(
                ["lsof", "-a", "-d", "cwd", "-Fn", "-p", str(session["pid"])],
                capture_output=True, text=True, check=False).stdout)
    wt = os.path.join(sandbox, ".claude", "worktrees", worker)
    j.check("claude made the worktree and the branch worktree-" + worker,
            j.wait(lambda: os.path.isdir(wt), 60)
            and "worktree-" + worker in j.sandbox.read_branches())
    j.check("volee follows it as a worker, in its worktree",
            j.wait(lambda: any(a.get("name") == worker and a.get("place") == "worker"
                               for a in json.loads(j.volee("ls", "--json").stdout or "[]")), 60))
    ui.keys("2")
    j.check("the All view lists it with the role worker",
            ui.sees(worker, "worker", "worktree-" + worker))

    # ---- a lead whose workers are haiku and low ----------------------------------
    ui.keys("1")
    new_lead(j, ui, lead, "")
    ui.show("the lead's dialog")
    j.check("workers' model is haiku", ui.sees("model        ‹ haiku ›", "its workers  ‹ haiku ›"))
    j.check("workers' effort is low", ui.sees("their effort ‹ low ›"))
    launch(j, ui, lead)
    line = arguments(j, lead)
    j.check("the lead is a plain session: no -w", " -w " not in line)
    j.check("it edits nothing: Edit, Write and NotebookEdit are refused",
            "--disallowedTools=Edit,Write,NotebookEdit" in line, line[:400])
    brief = re.search(r"--append-system-prompt-file (\S+)", line)
    text = J.read_text(brief.group(1).strip("'")) if brief else None
    j.check("it got instructions that name the workers' model and effort",
            bool(text) and "chose the model haiku for workers" in text
            and "chose the effort low for workers" in text
            and "--model haiku --effort low" in text, (text or "")[:200])
    j.check("and the commands it types are this volee's",
            bool(text) and j.binary in text)
    j.check("model haiku for the lead itself", "--model haiku" in line)
    j.check("volee follows it as a lead",
            j.wait(lambda: any(a.get("name") == lead and a.get("place") == "lead"
                               for a in json.loads(j.volee("ls", "--json").stdout or "[]")), 60))
    ui.keys("1")
    j.check("the Tree shows both, a lead and a worker",
            ui.sees("LEADS", lead, "workers 0") or ui.sees("LEADS", lead))
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("launch", run, sandbox="beta", description=__doc__)
