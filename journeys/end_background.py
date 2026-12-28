"""End a Claude Code background session (X): `n` does nothing, `y` runs `claude stop`.

A real haiku session is started with `claude --bg`, in a worktree of its own. volee lists it
among the background sessions. X opens a window that says the session is stopped by
`claude stop <id>`; `n` answers nothing, `esc` closes it and the session lives; X then `y` stops it, and its
worktree, its branch and its conversation stay. Proved by process ids, `claude agents`,
git and the transcript, never by what the agent says.

    python3 journeys/end_background.py
"""
import os
import re
import time

import common as C
import journey as J

IDLE = "Reply with exactly one word: ok. Do not use any tool."


def run(j):
    j.require("the journey's daemon starts", j.start_daemon())
    name = j.prefix + "-bg"
    worktree = os.path.join(j.sandbox.path, ".claude", "worktrees", name)
    branch = "worktree-" + name

    def entry():
        return next((s for s in j.claude_sessions() if s.get("name") == name), None)

    # The way a person starts one: `claude --bg`, with the journey's hooks and the shim.
    made = j.run([os.path.join(j.workdir, "bin", "claude"), "--bg", "--model", j.model,
                  "--name", name, "--permission-mode",
                  "acceptEdits", "--setting-sources", "project,local", "--settings",
                  j.hook_settings(), "-w", name, "--", IDLE],
                 cwd=j.sandbox.path)
    j.require("claude --bg backgrounds the session", made.returncode == 0
              and "backgrounded" in made.stdout, made.stdout + made.stderr)
    j.require("Claude Code lists it as a background session with a process",
              j.wait(lambda: (entry() or {}).get("kind") == "background"
                     and (entry() or {}).get("pid"), 90, 1), entry())
    short = entry()["id"]
    session_id = entry()["sessionId"]
    j.ids.append(session_id)
    j._write_allowed()
    pid = entry()["pid"]
    j.require("it finishes its turn", j.wait(lambda: (entry() or {}).get("status") == "idle", 90, 1))
    j.require("it works in a worktree of its own, on its own branch",
              j.wait(lambda: os.path.isdir(worktree) and branch in j.sandbox.read_branches(), 30))

    ui = j.interface()
    j.require("volee lists it", ui.sees(name, timeout=40))
    j.check("under the background sessions", ui.sees("ON THEIR OWN"))
    j.check("the process is alive", J.alive(pid))
    j.require("it is selected", C.find(ui, name), ui.screen())

    ui.keys("Space", "a", "k")
    j.require("X opens the window", ui.sees("claude stop", timeout=20))
    j.check("it says the background session is stopped by claude stop <id>",
            ui.sees("background session is stopped: claude stop " + short))
    j.check("it says the worktree and branch stay and nothing is merged or removed",
            ui.sees("worktree and branch stay", "Nothing is merged or removed"))
    time.sleep(1.2)
    ui.keys("n")
    j.check("n answers nothing: the window stays, and says which keys do",
            ui.sees("y confirms, esc cancels", "claude stop " + short), ui.screen())
    ui.keys("Escape")
    j.check("esc closes the window", ui.lacks("claude stop " + short), ui.screen())
    time.sleep(3)
    j.check("n and esc: the process is alive and Claude Code lists it as before",
            J.alive(pid) and (entry() or {}).get("pid") == pid
            and (entry() or {}).get("status") == "idle", entry())

    ui.keys("Space", "a", "k")
    j.require("X opens it again", ui.sees("claude stop " + short, timeout=20))
    time.sleep(1.2)
    ui.keys("y")
    j.check("y: the process of the session ends", j.wait(lambda: not J.alive(pid), 40))
    gone = entry()
    j.check("Claude Code no longer lists a live process for it",
            not gone or not gone.get("pid") or not J.alive(gone["pid"]), gone)
    j.check("the screen does not hide what happened (no error window)",
            ui.lacks("Claude Code gives no id", timeout=3) and ui.lacks("could not", timeout=3))
    ui.show("after y")
    j.check("the worktree stays", os.path.isdir(worktree))
    j.check("the branch stays", branch in j.sandbox.read_branches())
    j.check("its conversation stays: the transcript has the one prompt and its answer",
            len([p for p in Agent(j, name, session_id).prompts() if p.strip()]) == 1)
    ui.keys("Escape")
    j.check("q quits", C.quits(ui))


class Agent(J.Agent):
    def __init__(self, journey, name, session_id):
        super().__init__(journey, name, session_id, None)


if __name__ == "__main__":
    J.main("end-background", run, sandbox="alpha", description=__doc__)
