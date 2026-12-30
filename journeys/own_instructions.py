"""Your own instructions per role, in the settings: listed, counted, and opened by one key.

No agent. The window `,` opens has a last line, "your instructions". With no file it says
where one would go, and `e` creates none. The person then writes two files by hand, one
general and one for a project: the line lists them with their number of lines, never their
words, the arrows go from one to the other, and `e` opens the one shown in the editor of
`config.lua` (here a script that notes the file it was given). Seen at 80x24 and 200x56.
Proved by the files of the run: volee wrote none and changed none.

    python3 journeys/own_instructions.py
"""
import json
import os
import shlex
import time

import common as C
import journey as J

ROW = "▸ your instructions"
SIZES = ((80, 24), (200, 56))


def run(j):
    folder = os.path.join(j.config_dir, "instructions")
    seen = os.path.join(j.workdir, "edited")
    editor = os.path.join(j.workdir, "note-file")
    J.write_text(editor, '#!/bin/sh\nprintf "%s\\n" "$@" >> {}\n'.format(shlex.quote(seen)))
    os.chmod(editor, 0o700)
    j.config("  editors = {{ {{ name = \"note\", where = \"pane\", open = {}, open_dir = {} }} }},\n"
             .format(json.dumps(editor + " {file}"), json.dumps(editor + " {dir}")))
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface(cols=200, rows=56)
    j.require("the Tree is up", C.up(ui))

    def at(cols, rows):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        time.sleep(0.8)

    def opened():
        ui.keys(",")
        j.require("`,` opens the settings", ui.sees("settings of volee"), ui.screen())
        ui.keys("Up")
        j.require("the last line is the person's instructions", ui.sees(ROW), ui.screen())

    # ---- no file: where one would go, and none is created -----------------------------------
    opened()
    for cols, rows in SIZES:
        at(cols, rows)
        j.check("no file: the line says none and that volee creates none, at {}x{}".format(
            cols, rows), ui.sees(ROW, "none", "volee creates none", timeout=5), ui.screen())
        ui.show("no instructions, {}x{}".format(cols, rows))
    j.check("and where one would go", ui.sees("instructions/worker.md", timeout=5), ui.screen())
    ui.keys("e")
    j.check("e opens nothing and says why", ui.sees("volee creates no file", timeout=5),
            ui.screen())
    j.check("volee created no folder and no file", not os.path.exists(folder))
    ui.keys("Escape")

    # ---- the person writes two ----------------------------------------------------------------
    words = {"worker.md": "Always run the tests before you say it is done.\nKeep commits small.\n",
             os.path.join("projects", "shop", "coordinator.md"): "One.\nTwo.\nThree.\n"}
    for name, text in words.items():
        os.makedirs(os.path.dirname(os.path.join(folder, name)), exist_ok=True)
        J.write_text(os.path.join(folder, name), text)
    said = j.volee("instructions")
    j.check("`volee instructions` counts the general one", "2 lines" in said.stdout,
            (said.stdout[:400], said.stderr[:200]))
    opened()
    for cols, rows in reversed(SIZES):
        at(cols, rows)
        j.check("the line shows the first file and its size, at {}x{}".format(cols, rows),
                ui.sees(ROW, "worker · 2 lines", "1 of 2", "e open it", timeout=5), ui.screen())
        ui.show("two instruction files, {}x{}".format(cols, rows))
    j.check("their words are not on screen", "Always run the tests" not in ui.screen(),
            ui.screen())
    j.check("beside the list, every file with its size",
            ui.sees("coordinator in shop  3 lines", timeout=5), ui.screen())
    ui.keys("Right")
    j.check("the arrow goes to the file of the project",
            ui.sees("coordinator in shop · 3 lines", "2 of 2", timeout=5), ui.screen())
    at(80, 24)
    j.check("the same at 80x24", ui.sees("coordinator in shop · 3 lines", "2 of 2", timeout=5),
            ui.screen())
    ui.keys("Left")
    j.require("back on the general one", ui.sees("worker · 2 lines", timeout=5), ui.screen())
    ui.keys("e")
    target = os.path.join(folder, "worker.md")
    j.check("e gives that file to the editor", j.wait(
        lambda: os.path.basename(target) in (J.read_text(seen) or ""), 20, 0.5),
        (J.read_text(seen), ui.screen()))
    j.say("the editor was given: {}".format((J.read_text(seen) or "").strip()))
    j.check("volee changed neither file", all(
        J.read_text(os.path.join(folder, name)) == text for name, text in words.items()))
    found = sorted(os.path.relpath(os.path.join(root, name), folder)
                   for root, _, names in os.walk(folder) for name in names)
    j.check("and wrote no other", found == sorted(words), found)
    at(200, 56)
    if not ui.sees("settings of volee", timeout=1):
        C.back(ui)
    else:
        ui.keys("Escape")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("own-instructions", run, description=__doc__)
