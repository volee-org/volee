"""Drones: what an agent launched is shown under it, then ends.

A real haiku worker is launched by volee (`volee launch worker`, in a tab of the journey's
tmux server). It is asked to run a subagent, a command in the background and two scripts
detached from it (`nohup ... &`, reparented to launchd, no hook):

- the real case, `/bin/bash det.sh` that runs a program which is not Apple's (a copy of
  `sleep`), as `bash gate.sh` runs `cargo` and `python3`: volee finds it through the child
  that shows the launch variable and lists the detached script;
- the stated limit, a script that runs only Apple's binaries: the process table hides its
  environment, so it is NOT listed (expected, said in ADR 0034).

A second worker, started with `claude --bg`, detaches a script too. Then a session is started
with `claude --bg` BY HAND, on the same background service of Claude Code: what it detaches
must not be shown under volee's worker, even once that session ended, whether or not the
service handed it that worker's launch variable, which is measured and said. A second worker
of volee tells whether each carries its own; its script is shown under it all the same.

What lasts is held by files the journey creates, never by a fixed delay. Every script the
agents start ends when the journey says so, is stopped by the journey whatever its end, and
ends alone when the journey's process is gone or after a deadline of its own. Proved by the
process table, `volee ls --json`, the screen, never by what the agent says.

    python3 journeys/drones.py
"""
import json
import os
import re
import shutil
import signal
import subprocess
import time

import common as C
import journey as J
import ours

# How long a script may live at most, whatever happens to the journey.
DEADLINE = 900


class Release:
    """The folder of this run's scripts: what starts them, holds them and stops them."""

    def __init__(self, j):
        self.path = os.path.join(j.workdir, "release")
        os.makedirs(self.path, exist_ok=True)
        # The process table hides the environment of Apple's own binaries: a copy is a
        # program that is not Apple's, like `cargo` or `python3`.
        self.sleeper = os.path.join(self.path, "drone-sleep")
        shutil.copy("/bin/sleep", self.sleeper)

    def script(self, name, program=None):
        """Writes `<name>.sh`, which runs `program` until `go(name)`, then stops it: by its job,
        which is nothing once it ended, and never by its number."""
        path = os.path.join(self.path, name + ".sh")
        with open(path, "w", encoding="utf-8") as out:
            out.write("{3} {2} &\nwhile [ ! -f {0}.go ] && kill -0 {1} 2>/dev/null "
                      "&& [ $SECONDS -lt {2} ]; do sleep 0.5; done\nkill %1\n".format(
                          os.path.join(self.path, name), os.getpid(), DEADLINE,
                          program or self.sleeper))
        return path

    def detached(self, name, program=None):
        return "nohup /bin/bash {} >/dev/null 2>&1 & echo started".format(
            self.script(name, program))

    def go(self, name):
        """Lets the script end."""
        with open(os.path.join(self.path, name + ".go"), "w", encoding="utf-8"):
            pass

    def rows(self, word=""):
        """`(pid, command line)` of this run's own programs: a shell on one of its scripts,
        or its copy of `sleep`. Never the agent, whose prompt names them too."""
        listed = subprocess.run(["ps", "-axww", "-o", "pid=,command="], capture_output=True,
                                text=True, check=False).stdout
        wanted = re.compile(r"^(?:\S*/)?(?:(?:bash|zsh|sh) {0}/\S+\.sh|{0}/drone-sleep \d+)$".format(
            re.escape(self.path)))
        rows = [line.strip().split(None, 1) for line in listed.splitlines()]
        return [(int(row[0]), row[1]) for row in rows
                if len(row) == 2 and wanted.match(row[1].strip())
                and (not word or self.path + "/" + word + ".sh" in row[1])]

    def running(self, name):
        return [pid for pid, _ in self.rows(name)]

    def stop(self):
        """Stops everything the run's agents started from here."""
        for name in os.listdir(self.path):
            if name.endswith(".sh"):
                self.go(name[:-3])
        end = time.time() + 5
        while self.rows() and time.time() < end:
            time.sleep(0.3)
        for pid, _ in self.rows():
            left = ours.known(pid, self.path)
            if left:
                ours.send(left, signal.SIGKILL)
        time.sleep(0.3)
        return self.rows()


def task(release):
    return ("Do these steps in order, tersely. 1) Use the Agent tool (subagent_type Explore) to "
            "list the files of the current directory. 2) Run with Bash run_in_background true "
            "exactly: /bin/bash %s; echo bgdone. 3) Run with Bash in the foreground exactly this "
            "single command: %s. 4) Run with Bash in the foreground exactly this single command: "
            "%s. 5) Reply ok and stop. Do not wait for the background command and do not edit "
            "any file."
            % (release.script("bg"), release.detached("det"),
               release.detached("apple", "/bin/sleep")))


def detach_task(release, name):
    return ("Run with Bash in the foreground exactly this single command: %s. Then reply ok and "
            "stop. Do not edit any file." % release.detached(name))


def launch_variable(pid):
    """The launch variable in the environment of a process, or None. Nothing else of the
    environment is kept."""
    shown = subprocess.run(["ps", "eww", "-o", "command=", "-p", str(pid)],
                           capture_output=True, text=True, check=False).stdout
    found = re.findall(r" VOLEE_LAUNCH=([0-9a-f-]{36})(?= |$)", shown.strip())
    return found[-1] if found else None


def drones(j, name, source=None):
    """What volee lists under the agent `name`."""
    listed = (C.listed(j).get(name) or {}).get("subagents") or []
    return [d for d in listed if source in (None, d.get("source"))]


def program(j, name, script):
    """The drone that is `<script>.sh` under the agent `name`, or None."""
    return next((d for d in drones(j, name, "program") if d.get("kind") == script + ".sh"), None)


def shows(j, ui, *marks, timeout=60):
    """Whether the screen shows one of `marks` (a running drone's mark blinks)."""
    return j.wait(lambda: any(mark in ui.screen() for mark in marks), timeout)


def select(j, ui, name):
    for key in ("Escape", "Escape", "/"):
        ui.keys(key)
    ui.type(name)
    ui.keys("Enter")
    j.require(name + " is listed and selected", ui.sees(name, timeout=60))
    # The filter leaves the view on All (2): the drones are drawn in the Tree (1).
    ui.keys("1")


def open_sheet(ui):
    ui.keys("o")
    return ui.sees("LAUNCHED", timeout=15)


def evidence(j, release, name):
    """What the process table and volee say, for a failure to be understood."""
    return "programs: {}\nlisted: {}".format(release.rows(), json.dumps(drones(j, name)))


def foreground(j, ui, release):
    name = j.prefix + "-drone"
    # The way a person launches one, from a terminal of a multiplexer: in a tab.
    j.window([j.command, "launch", "worker", j.sandbox.path, name, task(release),
              "--model", j.model, "--effort", "low"], name="launch")
    found = j.wait(lambda: C.claude_line(name), 90)
    j.require("a claude process runs under the worker's name", found)
    j.ids.append(C.session_id(found))
    j._write_allowed()
    j.check("volee set VOLEE_LAUNCH in the agent's environment",
            launch_variable(found.split()[0]))

    select(j, ui, name)
    j.require("its subagent is listed under it (its mark, ◇ or ◆)",
              shows(j, ui, "◇", "◆", timeout=120), ui.screen()[-1500:])
    j.require("its background command is listed under it (▷ or ▶)",
              shows(j, ui, "▷", "▶", timeout=120), ui.screen()[-1500:])
    j.require("both detached scripts run",
              j.wait(lambda: release.running("det") and release.running("apple"), 120, 1))
    j.require("the detached script that runs a program of its own is listed (▫ or ▪)",
              shows(j, ui, "▫", "▪"), evidence(j, release, name))
    ui.show("the drones, running")
    j.require("the sheet lists them under LAUNCHED", open_sheet(ui), ui.screen()[-1800:])
    j.check("the command and the detached script are there, running",
            ui.sees("▷ bash", "▫ det.sh", "running", timeout=10), ui.screen()[-1800:])
    j.check("THE LIMIT, said: the script that runs only Apple's binaries is not listed "
            "(its environment is hidden, expected, ADR 0034)",
            release.running("apple") and not program(j, name, "apple"),
            evidence(j, release, name))
    ui.show("the sheet")
    ui.keys("Escape")

    # The command ends when the journey lets it, and volee says so.
    release.go("bg")
    j.require("the background command ends", j.wait(lambda: not release.running("bg"), 60, 1))
    j.require("the sheet says the command is done and keeps what Claude Code said last",
              open_sheet(ui) and ui.sees("done", "exit code 0", timeout=30),
              ui.screen()[-1800:])
    ui.keys("Escape")
    j.check("the detached script still runs, and is still listed",
            release.running("det") and (program(j, name, "det") or {"ended_at": 1})["ended_at"]
            is None, evidence(j, release, name))

    # The script ends when the journey lets it.
    release.go("det")
    j.require("the script ends", j.wait(lambda: not release.running("det"), 60, 1))
    j.require("and volee moves it to done: nothing runs, the script is among the finished",
              open_sheet(ui) and ui.sees("▫ det.sh", "done", timeout=30)
              and ui.lacks("running", timeout=15), ui.screen()[-1800:])
    ui.show("after the script ended")
    ui.keys("Escape")


def in_background(j, name):
    """Waits for the background session `name` and returns it."""
    def listed():
        return next((s for s in j.claude_sessions(unfiltered=True)
                     if s.get("name") == name and s.get("pid")), None)
    session = j.wait(listed, 90, 1)
    j.require("Claude Code lists " + name, session)
    j.ids.append(session["sessionId"])
    j._write_allowed()
    return session


def background(j, ui, release):
    """A worker volee starts with `claude --bg` (no multiplexer), then a session started by
    hand on the same background service."""
    name = j.prefix + "-drone-bg"
    env = {k: v for k, v in j.env.items() if not k.startswith(("TMUX", "TUIOS", "REX_", "HERDR"))}
    made = j.run([j.command, "launch", "worker", j.sandbox.path, name,
                  detach_task(release, "bgdet"), "--model", j.model, "--effort", "low"], env=env)
    j.require("volee launches a background worker", made.returncode == 0,
              made.stdout + made.stderr)
    own = launch_variable(in_background(j, name)["pid"])
    j.check("the launch variable reaches a session started with `claude --bg`", own)
    select(j, ui, name)
    j.require("its detached script runs", j.wait(lambda: release.running("bgdet"), 120, 1))
    j.check("it is listed under the background worker",
            j.wait(lambda: program(j, name, "bgdet"), 30, 1), evidence(j, release, name))
    ui.show("the background worker's drones")

    hand = j.prefix + "-by-hand"
    made = j.run([j.claude_program, "--bg", "--model", j.model, "--name", hand,
                  "--permission-mode", "auto", "--setting-sources", "project,local",
                  "--settings", j.hook_settings(), "--", detach_task(release, "hand")],
                 env=env, cwd=j.sandbox.path)
    j.require("a session is started by hand with `claude --bg`", made.returncode == 0,
              made.stdout + made.stderr)
    carried = launch_variable(in_background(j, hand)["pid"])
    j.say("MEASURE: a session started by hand after volee's worker carries {}".format(
        "no launch variable" if not carried else
        "THE WORKER'S launch variable" if carried == own else "another launch variable"))
    j.require("its detached script runs", j.wait(lambda: release.running("hand"), 120, 1),
              str(release.rows()))
    # Three readings of the process table.
    time.sleep(16)
    j.check("what the session started by hand detached is not shown under volee's worker",
            not program(j, name, "hand"), evidence(j, release, name))
    # Its session ends, its script does not: nothing alive contradicts the record any more.
    j.run([j.claude_program, "stop", in_background(j, hand)["id"]])
    j.require("the session started by hand is stopped", j.wait(lambda: not any(
        s.get("name") == hand and s.get("pid") for s in j.claude_sessions(unfiltered=True)), 30, 1))
    j.require("what it detached still runs", release.running("hand"), str(release.rows()))
    time.sleep(16)
    j.check("and is still not shown under volee's worker once that session ended",
            release.running("hand") and not program(j, name, "hand"), evidence(j, release, name))

    second = j.prefix + "-drone-second"
    made = j.run([j.command, "launch", "worker", j.sandbox.path, second,
                  detach_task(release, "second"),
                  "--model", j.model, "--effort", "low"], env=env)
    j.require("volee launches a second background worker", made.returncode == 0,
              made.stdout + made.stderr)
    carried = launch_variable(in_background(j, second)["pid"])
    j.say("MEASURE: the second background worker of volee carries {}".format(
        "no launch variable" if not carried else
        "THE FIRST ONE'S launch variable" if carried == own else "one of its own"))
    select(j, ui, second)
    j.require("its detached script runs too",
              j.wait(lambda: release.running("second"), 120, 1), str(release.rows()))
    j.check("it is listed under the second worker, whatever launch variable it carries",
            j.wait(lambda: program(j, second, "second"), 30, 1), evidence(j, release, second))
    j.check("and not under the first one", not program(j, name, "second")
            and program(j, name, "bgdet"), evidence(j, release, name))
    ui.show("the second background worker's drones")
    for script in ("bgdet", "hand", "second"):
        release.go(script)
    j.check("the three scripts end",
            j.wait(lambda: not any(map(release.running, ("bgdet", "hand", "second"))), 60, 1),
            str(release.rows()))


def run(j):
    release = Release(j)
    try:
        j.require("the journey's daemon starts", j.start_daemon())
        ui = j.interface()
        j.require("the Tree is up", ui.sees("1 Tree"))
        failed = False
        try:
            foreground(j, ui, release)
        except J.Stop:
            failed = True
        # The background part is measured even when the first one failed: its checks stay
        # failures, but the measure is not lost.
        background(j, ui, release)
        ui.keys("Escape")
        ui.keys("Escape")
        ui.keys("q")
        j.check("q quits", ui.sees("volee-ended 0"))
        if failed:
            raise J.Stop()
    finally:
        left = release.stop()
        j.check("nothing the agents started is left running", not left, str(left))


if __name__ == "__main__":
    J.main("drones", run, sandbox="alpha", description=__doc__)
