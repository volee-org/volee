"""volee was updated and its old daemon still runs: volee says to restart it, and how.

The daemon of the version before and a real agent (haiku) it launched. The installed program is
replaced by the new one, and a new window opens: it is not the old one, so running it again
would change nothing. Its `STALE` line gives the command that restarts the daemon, whole, at the
three sizes. What the daemon does not know (a place in a mission, the agents to resume) says the
same, never `unknown method` nor "no agent was cut". The person then types that command as it is
shown: the agent keeps its process and its conversation, the window comes back by itself.

    VOLEE_JOURNEY_OLDER=<a copy of volee 0.23.1> python3 journeys/older_daemon.py

Without `VOLEE_JOURNEY_OLDER`, the older volee is built from this tree (as `stale_window` does):
it knows every method, so what an older one does not know is not checked, and the run says so.
"""
import os

import common as C
import journey as J
from common import REST, listed, state
from resume import running
from stale_window import LOOK, SIZES, build_older, install, older_first, resize, version_of

COMMAND = "volee daemon stop && volee daemon start"


def run(j):
    newer, older = j.binary, build_older(j.workdir)
    old, new = version_of(older), version_of(newer)
    j.require("the two builds have versions that differ", old and new and old != new,
              "{} / {}".format(old, new))
    installed = os.path.join(j.workdir, "install", "volee")
    install(older, installed)
    j.binary = installed
    j.guard.own = installed
    j.env["VOLEE_COMMAND"] = "volee"  # As a person types it, not the path of the run.
    j._write_wrapper()
    j.require("the daemon starts on the older build", j.start_daemon())
    daemon = j.daemon_pid

    name = j.prefix + "-w"
    made = j.volee("launch", "worker", j.sandbox.path, name, "Reply with the single word ready.",
                   "--model", "haiku", "--effort", "low")
    j.require("the older volee launches an agent", made.returncode == 0, made.stderr[-300:])
    found = j.wait(lambda: listed(j).get(name), 90, 1)
    j.require("which is listed", found)
    session = found["session_id"]
    j.ids.append(session)
    j._write_allowed()
    j.require("and rests", j.wait(lambda: state(listed(j).get(name)) in REST, 90, 1))
    pids = [row["pid"] for row in running(j, session)]
    j.require("it has one process", len(pids) == 1, pids)

    # ---- volee is updated, not its daemon -----------------------------------------------------
    install(newer, installed)
    ui = j.interface(cols=80, rows=24)
    j.require("a new window says the daemon is not the installed one",
              ui.sees("STALE", timeout=LOOK), ui.screen()[:600])
    for columns, rows in SIZES:
        resize(j, ui, columns, rows)
        j.check("at {}x{} it gives the whole command".format(columns, rows),
                ui.sees(COMMAND, "daemon " + old.split()[0], timeout=15), ui.screen()[:500])
        j.check("at {}x{} it does not say to quit and run volee again".format(columns, rows),
                "old window" not in ui.screen() and "run volee again" not in ui.screen())
        ui.show("the daemon to restart, {}x{}".format(columns, rows))

    placed = j.volee("launch", "worker", j.sandbox.path, j.prefix + "-no", "Reply ready.",
                     "--mission", j.prefix + "-m", "--model", "haiku")
    resumed = j.volee("resume")
    with open(older, "rb") as binary:
        knows = b"mission.seat" in binary.read()
    if knows:
        j.say("this older volee knows every method: what it would not know is not checked")
    else:
        for what, done in (("a worker of a mission", placed), ("volee resume", resumed)):
            said = done.stdout + done.stderr
            j.check(what + " is refused with the command", done.returncode != 0
                    and COMMAND in said, said)
            j.check(what + " says nothing false", "unknown method" not in said
                    and "no agent was cut" not in said, said)
        j.check("no agent was started for it", j.prefix + "-no" not in listed(j))

    # ---- the person does what it says ---------------------------------------------------------
    shell = j.window(["sh"], name="shell")
    shell.type(COMMAND + "; echo ended $?")
    shell.keys("Enter")
    j.require("the command, typed as shown, ends well", shell.sees("ended 0", timeout=60),
              shell.screen()[-500:])
    j.daemon_status()
    j.check("another daemon runs, the installed one", j.daemon_pid != daemon
            and new in j.volee("daemon", "status").stdout, j.volee("daemon", "status").stdout)
    j.check("the agent has the same process", [r["pid"] for r in running(j, session)] == pids)
    j.check("and is still listed at rest", j.wait(
        lambda: state(listed(j).get(name)) in REST, 60, 1), listed(j).get(name))
    j.check("the window left open is quiet again by itself",
            ui.lacks("STALE", timeout=LOOK) and ui.sees(name),
            ui.screen()[:600])
    done = j.volee("resume")
    j.check("and volee resume can say that nobody was cut", done.returncode == 0
            and "no agent was cut" in done.stdout, done.stdout + done.stderr)
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    older_first()
    J.main("older-daemon", run, sandbox="alpha", description=__doc__)
