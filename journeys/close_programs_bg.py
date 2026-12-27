"""Closing a mission of background agents never stops what a session started by hand left.

Claude Code has one background service for every `claude --bg` session, and hands the
environment it was started with to all of them: a session a person starts by hand can carry
the launch variable of volee's agent. With no multiplexer, volee starts a mission in that
service (haiku); its worker runs a program that detaches itself. Then a session is started
by hand with `claude --bg`, runs the same program, and is stopped: no living agent says any
more whose that program is. `volee mission close` stops the worker's program, and only it.
Whether the second program really carried the mission's launch is measured and said. Proved
by the process table and the command's report, never by an agent's words.

    python3 journeys/close_programs_bg.py
"""
import os
import re
import signal
import subprocess

import journey as J
import ours
from close_programs import NAME, SOURCE, row
from common import rest_for_good


def variable(pid, name):
    """The value of one variable in the environment of a process, or None."""
    shown = subprocess.run(["ps", "eww", "-o", "command=", "-p", str(pid)],
                           capture_output=True, text=True, check=False).stdout
    found = re.findall(r" {}=([0-9a-f-]{{36}})(?= |$)".format(name), shown.strip())
    return found[-1] if found else None


def run(j):
    program = os.path.join(j.workdir, NAME)
    J.write_text(program + ".c", SOURCE)
    built = subprocess.run(["cc", "-o", program, program + ".c"], capture_output=True, text=True, check=False)
    j.require("the program that outlives its agent is built", built.returncode == 0, built.stderr[:300])
    pids = {who: os.path.join(j.workdir, who + ".pid") for who in ("worker", "hand")}
    try:
        _run(j, program, pids)
    finally:
        for file in pids.values():
            pid = J.read_text(file)
            left = pid and ours.known(pid, program)
            if left:
                ours.send(left, signal.SIGTERM)


def _run(j, program, pids):
    sandbox = j.sandbox.path
    mission, worker, hand = j.prefix + "-m", j.prefix + "-mw", j.prefix + "-by-hand"
    env = {k: v for k, v in j.env.items() if not k.startswith(("TMUX", "TUIOS", "REX_", "HERDR"))}
    j.require("the journey's daemon starts", j.start_daemon())
    objective = ("Never release a worker. Launch exactly one worker named {} in the repository {} with this task: run this "
                 "Bash command: {} {} , then reply ok. Nothing else.").format(
                     worker, sandbox, program, pids["worker"])
    made = j.run([j.command, "launch", "mission", mission, objective, "--repo", sandbox,
                  "--model", "haiku", "--effort", "low", "--worker-model", "haiku",
                  "--worker-effort", "low"], env=env)
    j.require("volee launches a mission in the background", made.returncode == 0, made.stdout + made.stderr)

    def session(name):
        return next((s for s in j.claude_sessions(unfiltered=True)
                     if s.get("name") == name and s.get("pid")), None)
    for name in (mission, worker):
        found = j.wait(lambda n=name: session(n), 240, 2)
        j.require("Claude Code lists " + name, found)
        j.check(name + " is a background session", found.get("kind") == "background", found.get("kind"))
        j.ids.append(found["sessionId"])
        j._write_allowed()
    j.require("the worker's program runs", j.wait(lambda: J.read_text(pids["worker"]), 180, 1))
    ours = J.read_text(pids["worker"])

    # ---- a session a person starts by hand, and that is over ----------------------------
    made = j.run([j.claude_program, "--bg", "--model", "haiku", "--name", hand,
                  "--permission-mode", "auto", "--setting-sources", "project,local",
                  "--settings", j.hook_settings(), "--",
                  "Run with Bash exactly this command: {} {} . Then reply ok and stop.".format(
                      program, pids["hand"])], env=env, cwd=sandbox)
    j.require("a session is started by hand with `claude --bg`", made.returncode == 0, made.stdout + made.stderr)
    found = j.wait(lambda: session(hand), 90, 1)
    j.require("Claude Code lists it", found)
    j.ids.append(found["sessionId"])
    j._write_allowed()
    j.require("its program runs", j.wait(lambda: J.read_text(pids["hand"]), 180, 1))
    theirs = J.read_text(pids["hand"])
    j.require("both programs detached themselves",
              all(row(pid).split()[:2] == ["1", program] for pid in (ours, theirs)), (row(ours), row(theirs)))
    launches = [variable(pid, "VOLEE_LAUNCH") for pid in (ours, theirs)]
    j.say("MEASURE: the program of the session started by hand carries {}".format(
        "no launch" if not launches[1] else
        "THE SAME launch as the worker's" if launches[0] == launches[1] else "another launch"))
    j.check("each program names the session that started it",
            variable(theirs, "CLAUDE_CODE_SESSION_ID") == found["sessionId"]
            and variable(ours, "CLAUDE_CODE_SESSION_ID") not in (None, found["sessionId"]),
            [variable(pid, "CLAUDE_CODE_SESSION_ID") for pid in (ours, theirs)])
    rest_for_good(j, "the mission rests for good, its coordinator told of its worker",
                  [mission, worker], [worker])
    stopped = j.run([j.claude_program, "stop", found["id"]], env=env)
    j.require("the session started by hand is stopped", stopped.returncode == 0
              and j.wait(lambda: not session(hand), 30, 1), stopped.stdout + stopped.stderr)
    j.require("and its program outlives it", bool(row(theirs)))

    # ---- the close -------------------------------------------------------------------------
    dry = j.volee("mission", "close", mission, "--dry-run").stdout
    would = [line for line in dry.splitlines() if line.startswith("Would stop, if")]
    j.check("the dry run would stop the worker's program",
            any("pid {},".format(ours) in line for line in would), dry[:1800])
    j.check("and not the one of the session started by hand",
            not any("pid {},".format(theirs) in line for line in would), dry[:1800])
    done = j.volee("mission", "close", mission)
    j.require("`volee mission close` closes the mission", done.returncode == 0, done.stderr[:600])
    j.say(done.stdout.strip())
    j.check("the worker's program is stopped", not row(ours), row(ours))
    j.check("the program of the session started by hand still runs", bool(row(theirs)))


if __name__ == "__main__":
    J.main("close-programs-bg", run, sandbox="alpha", description=__doc__)
