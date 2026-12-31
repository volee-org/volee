"""Shown: what a command of an agent writes is read in volee, live (ADR 0074).

A real haiku worker is launched by volee. It is asked to run a command in the background
that writes coloured lines and rewrites one in place, to detach two scripts (one writes to a
file, the other to nowhere), then to run a long command in the foreground and one that fails.

`O` on the worker opens the window of what it launched. For each one the journey checks what
a person sees: the lines of the command in the background arrive by themselves, without a
colour code and without the state a line had before it was rewritten; going up freezes the
text and counts what arrives, `G` follows again; the command in the foreground and the
detached script that writes to a file are read too; the one that writes nowhere says so, and
that it does run; zoomed on, the card of the agent says the last lines of what runs; a
command in the background that failed is the first one shown, with what
it wrote; the one in the foreground, once ended, shows what Claude Code gave its agent, read
from the event volee stored, and says so; `V` then `y` copy a line of it. The window is
drawn at four sizes of terminal.

Nothing volee does there stops a command nor writes to it: every script runs, under the same
process, after the window was used, and the file a script writes to only ever grew.

What lasts is held by files the journey creates, and every script ends when the journey says
so, is stopped by it whatever its end, and ends alone if the journey is gone. Proved by the
screen and the process table, never by what the agent says. The lines are made up.

    python3 journeys/shown.py
"""
import os
import re

import common as C
import drones as D
import journey as J

SIZES = [(280, 84), (120, 40), (80, 24)]


class Scripts(D.Release):
    """Scripts that write a numbered line twice a second until the journey lets them end."""

    def writer(self, name, line, code=0):
        path = os.path.join(self.path, name + ".sh")
        with open(path, "w", encoding="utf-8") as out:
            out.write("{sleeper} {deadline} &\nn=0\n"
                      "while [ ! -f {go}.go ] && kill -0 {pid} 2>/dev/null "
                      "&& [ $SECONDS -lt {deadline} ]; do n=$((n+1)); printf '{line}\\n' $n; "
                      "sleep 0.5; done\nkill %1\nexit {code}\n".format(
                          sleeper=self.sleeper, deadline=D.DEADLINE, pid=os.getpid(),
                          go=os.path.join(self.path, name), line=line, code=code))
        return path


def task(scripts):
    kept = os.path.join(scripts.path, "kept.log")
    return ("Do these steps in order, tersely. 1) Run with Bash run_in_background true exactly: "
            "/bin/bash %s 2) Run with Bash run_in_background true exactly: /bin/bash %s 3) Run "
            "with Bash in the foreground exactly this single command: "
            "nohup /bin/bash %s > %s 2>&1 & echo started 4) Run with Bash in the foreground "
            "exactly this single command: nohup /bin/bash %s >/dev/null 2>&1 & echo started "
            "5) Run with Bash in the foreground, with timeout 600000, exactly: /bin/bash %s "
            "6) Reply ok and stop. "
            "Never wait for a background command, never read its output, never stop anything "
            "and do not edit any file."
            % (scripts.writer("bg", r"\033[32mloading\rbgline-%s\033[0m"),
               scripts.writer("broken", "brokenline-%s", code=3),
               scripts.writer("kept", "keptline-%s"), kept,
               scripts.writer("quiet", "quietline-%s"),
               scripts.writer("front", "frontline-%s")))


def turn_to(j, ui, *marks, tries=8):
    """Presses `tab` until the window shows every one of `marks`."""
    for _ in range(tries):
        if ui.sees(*marks, timeout=4):
            return True
        ui.keys("Tab")
    return ui.sees(*marks, timeout=4)


def newest(ui, word):
    """The highest number of the lines `<word>-<n>` on the screen, or 0."""
    seen = [int(n) for n in re.findall(re.escape(word) + r"-(\d+)", ui.screen())]
    return max(seen, default=0)


def text_rows(ui, word):
    return [row for row in ui.screen().splitlines() if word + "-" in row]


def window(j, ui, scripts):
    name = j.prefix + "-shown"
    ui.keys("O")
    j.require("O opens the window of what it launched",
              ui.sees("launched by", "OUTPUT", "esc back", timeout=15), ui.screen()[-2500:])

    j.require("the command in the background is read: its lines are there",
              turn_to(j, ui, "bgline-", "follows the end"), ui.screen()[-2500:])
    screen = ui.screen()
    j.check("without a colour code, nor what the line said before it was rewritten",
            "[32m" not in screen and "loading" not in screen and "[0m" not in screen, screen)
    j.check("the whole command and its state are said", ui.sees("$ /bin/bash", "runs, for"),
            ui.screen()[-2500:])
    j.check("and when it last wrote", ui.sees("last line", timeout=10), ui.screen()[-2500:])
    before = newest(ui, "bgline")
    j.check("the lines arrive by themselves",
            j.wait(lambda: newest(ui, "bgline") >= before + 3, 15), ui.screen()[-1500:])
    ui.show("the command in the background, live")

    ui.keys("Up", "Up")
    frozen = text_rows(ui, "bgline")[:5]
    j.check("gone up, the lines that arrive are counted",
            ui.sees("new line", "G goes back to the end", timeout=10), ui.screen()[-1500:])
    j.check("and no line moved: the first ones shown are where they were",
            text_rows(ui, "bgline")[:5] == frozen,
            "\n".join(text_rows(ui, "bgline")))
    ui.show("gone up")
    last = newest(ui, "bgline")
    ui.keys("G")
    j.check("G goes back to the end, which follows again",
            ui.sees("follows the end", timeout=10)
            and j.wait(lambda: newest(ui, "bgline") > last, 10), ui.screen()[-1500:])

    j.check("the command the agent waits for is read too, by its shell",
            turn_to(j, ui, "frontline-", "follows the end"), ui.screen()[-2500:])
    before = newest(ui, "frontline")
    j.check("live", j.wait(lambda: newest(ui, "frontline") >= before + 2, 15),
            ui.screen()[-1500:])
    ui.show("the command in the foreground, live")

    j.check("the detached script that writes to a file is read from that file",
            turn_to(j, ui, "keptline-"), ui.screen()[-2500:])
    ui.show("a detached script, with a file")
    j.check("the one that writes nowhere says so, and that it does run",
            turn_to(j, ui, "thrown away", "does run"), ui.screen()[-2500:])
    ui.show("a detached script, to nowhere")
    ui.keys("Escape")
    j.check("esc gives the tree back, on the same agent",
            ui.lacks("launched by", timeout=10) and ui.sees("TREE", "▣ ", name, timeout=10),
            ui.screen()[-1500:])


def sizes(j, scripts):
    name = j.prefix + "-shown"
    for cols, rows in SIZES:
        other = j.interface(cols=cols, rows=rows)
        j.require("a window of {}x{} is up".format(cols, rows), C.up(other))
        D.select(j, other, name)
        other.keys("O")
        j.check("at {}x{} the output is read".format(cols, rows),
                turn_to(j, other, "bgline-", "esc back"), other.screen()[-2500:])
        other.show("{}x{}".format(cols, rows))
        other.keys("Escape")
        j.check("q quits it", C.quits(other))


def ended(j, ui, scripts):
    scripts.go("front")
    j.require("the command in the foreground ends when the journey lets it",
              j.wait(lambda: not scripts.running("front"), 60, 1))
    scripts.go("broken")
    j.require("a command in the background fails",
              j.wait(lambda: not scripts.running("broken"), 60, 1))
    j.require("and volee hears of it", ui.sees("✗", timeout=60), ui.screen()[-1500:])
    ui.keys("O")
    j.check("O opens on the failure, with what it wrote",
            ui.sees("launched by", "brokenline-", "failed", timeout=20), ui.screen()[-2500:])
    ui.show("a command in the background that failed")
    j.check("the command in the foreground, ended: what Claude Code gave its agent is read, and said",
            turn_to(j, ui, "frontline-", "what Claude Code gave its agent"), ui.screen()[-2500:])
    ui.keys("V")
    j.check("V selects a line of it", ui.sees("VISUAL LINE", "1 line", timeout=10),
            ui.screen()[-1500:])
    ui.keys("k")
    j.check("k takes the line above too", ui.sees("2 lines", timeout=10), ui.screen()[-1500:])
    ui.show("selecting, from the keyboard")
    ui.keys("y")
    j.check("y copies and leaves the selection, the window still open",
            ui.sees("Copied 2 lines", "launched by", timeout=10)
            and ui.lacks("VISUAL", timeout=10), ui.screen()[-1500:])
    ui.show("a command in the foreground that ended")
    scripts.go("bg")
    j.require("the command in the background ends", j.wait(lambda: not scripts.running("bg"), 60, 1))
    j.check("ended, its output is still read, and it no longer says that it runs",
            turn_to(j, ui, "bgline-", "the end") and ui.lacks("follows the end", timeout=30),
            ui.screen()[-2500:])
    ui.show("the command in the background, ended")
    ui.keys("Escape")


def run(j):
    scripts = Scripts(j)
    try:
        j.require("the journey's daemon starts", j.start_daemon())
        ui = j.interface()
        j.require("the Tree is up", C.up(ui))
        name = j.prefix + "-shown"
        j.window([j.command, "launch", "worker", j.sandbox.path, name, task(scripts),
                  "--model", j.model, "--effort", "low"], name="launch")
        found = j.wait(lambda: C.claude_line(name), 90)
        j.require("a claude process runs under the worker's name", found)
        j.ids.append(C.session_id(found))
        j._write_allowed()
        D.select(j, ui, name)
        names = ("bg", "broken", "kept", "quiet", "front")
        j.require("the five scripts run, the agent waiting for the last",
                  j.wait(lambda: all(map(scripts.running, names)), 240, 1), str(scripts.rows()))
        pids = {script: scripts.running(script) for script in names}
        kept = os.path.join(scripts.path, "kept.log")
        size = os.path.getsize(kept)

        window(j, ui, scripts)
        ui.keys("+")
        j.check("zoomed on the agent, the last lines of what runs are said, by themselves",
                ui.sees("frontline-", "keptline-", "last line", timeout=15), ui.screen()[-3000:])
        before = newest(ui, "frontline")
        j.check("and they change", j.wait(lambda: newest(ui, "frontline") > before, 10),
                ui.screen()[-3000:])
        ui.show("the zoom, with the last lines")
        ui.keys("-")
        sizes(j, scripts)

        j.check("NOTHING WAS STOPPED NOR WRITTEN TO: every script runs under the same process",
                {script: scripts.running(script) for script in names} == pids,
                "{} then {}".format(pids, scripts.rows()))
        with open(kept, encoding="utf-8") as out:
            written = out.read().split()
        j.check("and the file a script writes to only grew, with its own lines",
                os.path.getsize(kept) > size
                and all(re.fullmatch(r"keptline-\d+", line) for line in written), str(written[-5:]))
        ended(j, ui, scripts)
        j.check("q quits", C.quits(ui))
    finally:
        left = scripts.stop()
        j.check("nothing the agent started is left running", not left, str(left))


if __name__ == "__main__":
    J.main("shown", run, sandbox="alpha", description=__doc__)
