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

import common as C
import journey as J
from common import arguments, choose, launch, new_lead, to_field


def run(j):
    sandbox = j.sandbox.path
    j.require("the journey's daemon starts", j.start_daemon())
    worker, lead = j.prefix + "-w", j.prefix + "-boss"
    # The person's own instructions for a worker (ADR 0078): a file beside config.lua.
    own = os.path.join(j.config_dir, "instructions")
    os.makedirs(own, exist_ok=True)
    with open(os.path.join(own, "worker.md"), "w") as file:
        file.write("Sign your last message with the word heron.\n")
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))

    # ---- a mission that one agent does, from space a w -------------------------------------------------------
    ui.keys("Space", "a", "w")
    j.require("the dialog opens on what is wanted", ui.sees("new mission", "▸ what", "‹ one ›"))
    ui.type("Reply with the single word ok. Use no tool.")
    j.require("the cursor goes to the path", to_field(ui, "path"))
    ui.type(sandbox[:-1])  # Everything but the last letter of `beta`.
    j.check("a suggestion lists the repository, said to be one",
            ui.sees("› " + sandbox + "/", "git repository"))
    ui.keys("Tab")
    j.check("tab completes the path", ui.sees("path         " + sandbox + "/"))
    j.require("tab leaves the path for the name", to_field(ui, "name"))
    ui.type(worker)
    choose(j, ui, "model", "haiku")
    choose(j, ui, "effort", "low")
    j.check("the dialog shows the command it will run",
            ui.sees("WILL RUN", "claude --bg -w " + worker, "haiku"))
    j.check("it says which of the person's own instructions the launch reads first",
            ui.sees("your instructions first: worker.md (1 line)"), ui.screen())
    # Questions first: off unless ticked, and the form says what it does.
    j.require("the cursor can go to questions", to_field(ui, "questions"))
    j.check("questions first is off, and said", ui.sees("▸ questions    [ ] first", "it asks"))
    ui.keys("Space")
    j.check("space ticks it", ui.sees("▸ questions    [x] first"), ui.screen())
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
    brief = re.search(r"--append-system-prompt-file (\S+)", line)
    text = J.read_text(brief.group(1).strip("'")) if brief else ""
    j.check("its brief starts with the person's own words, as written",
            text.startswith("THE PERSON'S OWN INSTRUCTIONS")
            and "Sign your last message with the word heron.\n" in text, text[:300])
    j.check("then volee's text for a worker, with the lines the person agreed to",
            "After two failed tries on the same problem, stop and say it" in text
            and 'a line "not verified:"' in text
            and "ends with something one can try, and says how" in text, text[:300])
    j.check("questions first is one line of it, before what always holds, which is last",
            0 < text.find("QUESTIONS FIRST") < text.find("THE BRANCH OF THE MISSION")
            < text.find("WHAT ALWAYS HOLDS")
            and "Never wait in a loop" in text.split("WHAT ALWAYS HOLDS")[-1], text[-700:])
    j.check("it runs in the repository typed, not in volee's directory",
            os.path.realpath(sandbox) in subprocess.run(
                ["lsof", "-a", "-d", "cwd", "-Fn", "-p", str(session["pid"])],
                capture_output=True, text=True, check=False).stdout)
    wt = os.path.join(sandbox, ".claude", "worktrees", worker)
    j.check("the worktree of the mission is made, on the branch mission/" + worker,
            j.wait(lambda: os.path.isdir(wt), 60)
            and "mission/" + worker in j.sandbox.read_branches())
    j.check("volee follows it as a worker, in its worktree",
            j.wait(lambda: any(a.get("name") == worker and a.get("place") == "worker"
                               for a in json.loads(j.volee("ls", "--json").stdout or "[]")), 60))
    C.to_list(ui)
    j.check("the list has it, as a mission", j.wait(
        lambda: any(worker in line and ("▣" in line or "mission" in line) for line in C.view(ui)), 15), ui.screen())

    # ---- a lead whose workers are haiku and low ----------------------------------
    C.to_tree(ui)
    new_lead(j, ui, lead, "")
    ui.show("the lead's dialog")
    j.check("workers' model is haiku", ui.sees("model        ‹ haiku ›", "its agents   ‹ haiku ›"))
    j.check("workers' effort is low", ui.sees("their effort ‹ low ›"))
    launch(j, ui, lead)
    line = arguments(j, lead)
    j.check("the lead is a plain session: no -w", " -w " not in line)
    j.check("it edits nothing: Edit, Write and NotebookEdit are refused",
            "--disallowedTools=Edit,Write,NotebookEdit" in line, line[:400])
    brief = re.search(r"--append-system-prompt-file (\S+)", line)
    text = J.read_text(brief.group(1).strip("'")) if brief else None
    j.check("it got instructions that name the workers' model and effort",
            bool(text) and "chose the model haiku for what you launch" in text
            and "chose the effort low for what you launch" in text
            and "--model haiku --effort low" in text, (text or "")[:200])
    j.check("the lead's brief ends with what always holds, and has none of a worker's words",
            bool(text) and "heron" not in text
            and "Never wait in a loop" in text.split("WHAT ALWAYS HOLDS")[-1]
            and "Only when volee asks for your notes" in text, (text or "")[-400:])
    j.check("and the commands it types are this volee's",
            bool(text) and j.binary in text)
    j.check("model haiku for the lead itself", "--model haiku" in line)
    j.check("volee follows it as a lead",
            j.wait(lambda: any(a.get("name") == lead and a.get("place") == "lead"
                               for a in json.loads(j.volee("ls", "--json").stdout or "[]")), 60))
    j.check("the rail has a lead, and the one that does the mission",
            ui.sees("LEADS", lead, "MISSIONS", worker), ui.screen())
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("launch", run, sandbox="beta", description=__doc__)
