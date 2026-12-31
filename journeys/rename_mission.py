"""A mission is given another name, and nothing else of it moves (ADR 0068).

One agent (haiku) in a mission of its own. The person renames it in the interface with
`space a n`, then with `volee mission rename`.
- The new name is on screen in both interfaces at once, in `volee mission ls`, and after the
  daemon was stopped and started again.
- The branch, the worktree, the session and the actions are the same. The same agent gets one more
  action asked under the first name, and says that it is done under it.
- A name with a space goes nowhere. A name the mission has or had is not one for a new mission.
- It is closed by its new name, and has it in the closed ones.
Proved by `volee mission show --json`, `volee ls`, git and the disk, never by an agent's words.

The agent works in the auto mode of Claude Code, as every agent volee starts. When the automatic
check of that mode refuses the call by which it says an action done, and the agent then stops,
the journey ends there, NOT PROVEN (`Journey.wait_unless_checked`): neither red nor green, and
played again once by the runner. It never gets round that check.

    python3 journeys/rename_mission.py
"""
import json
import os

import common as C
import journey as J
from common import REST, card, listed, state

TITLE = "another name for a mission"


def asked(j, mission):
    """The state of each action somebody asked for or started. A real agent may propose a step
    of its own when it says done (`--next`, once with the word none): nobody started it, it
    stays `next`, and it is no part of what is checked here."""
    return [a["state"] for a in card(j, mission).get("actions", [])
            if not a.get("release") and not (a["origin"] == "proposed" and a["state"] == "next")]


def rests(j, name):
    return j.wait(lambda: state(listed(j).get(name)) in REST, 240, 1)


def halted(j, name):
    """Whether the agent is at rest, asks the person or ended: nothing more comes from it alone."""
    return state(listed(j).get(name)) in REST + ("needs-input", "failed", "stopped")


def rename(j, *names):
    done = j.volee("mission", "rename", *names)
    return done.returncode == 0, done.stdout + done.stderr


def run(j):
    git, sandbox = j.sandbox.git, j.sandbox.path
    before = set(j.sandbox.read_branches())
    first, second, third = (j.prefix + end for end in ("-proto", "-basket", "-trolley"))
    j.require("the journey's daemon starts", j.start_daemon())
    one, two = j.interface(), j.interface()
    j.tmux("resize-window", "-t", two.window, "-x", "100", "-y", "30")

    done = j.volee("launch", "worker", sandbox, first, "Create the file trials/{}.txt with the "
                   "line `one` and commit only that file. Nothing else.".format(first),
                   "--model", "haiku", "--effort", "low")
    j.require("the person launches a worker", done.returncode == 0, done.stdout + done.stderr)
    j.require("volee lists it", j.wait(lambda: listed(j).get(first), 90, 1), sorted(listed(j)))
    session = listed(j)[first]["session_id"]
    j.ids.append(session)
    j._write_allowed()
    j.require("its action is done", j.wait_unless_checked(
        lambda: asked(j, first) == ["done"], 300, 2, session, lambda: halted(j, first)), card(j, first))
    j.require("it rests", rests(j, first), listed(j).get(first))
    was = card(j, first)

    # ---- in the interface -------------------------------------------------------------------
    j.require("its agent is found", C.find(one, first), one.screen())
    C.to_tree(one)
    one.keys("Space", "a", "n")
    j.require("space a n asks for the name", one.sees("another name for", first), one.screen())
    one.show("the window")
    j.check("it says that the branch stays", one.sees("mission/" + first), one.screen())
    one.keys("C-u")
    one.type("a name")
    one.keys("Enter")
    j.check("a name with a space goes nowhere", one.sees("a name is up to")
            and not card(j, first).get("shown"), one.screen())
    one.keys("C-u")
    one.type(second)
    one.keys("Enter")
    j.require("it has the new name", j.wait(lambda: card(j, first).get("shown") == second, 20),
              card(j, first))
    one.keys("Escape")
    j.check("on this screen", one.sees(second, timeout=15), one.screen())
    j.check("and in the other interface", two.sees(second, timeout=15), two.screen())
    one.show("renamed, 200x50")
    two.show("renamed, 100x30")

    # ---- nothing else moved -----------------------------------------------------------------
    now = card(j, second)
    j.check("its actions are the same", now.get("actions") == was["actions"], now.get("actions"))
    j.check("its branch too", now.get("trees") == was["trees"], now.get("trees"))
    where = os.path.join(sandbox, ".claude", "worktrees", first)
    j.check("its worktree is on it", git("-C", where, "branch", "--show-current").stdout.strip()
            == "mission/" + first)
    j.check("no branch was made", not [b for b in j.sandbox.read_branches() if second in b],
            sorted(j.sandbox.read_branches()))
    j.check("its agent is the same session", listed(j)[first]["session_id"] == session, listed(j))
    done = j.volee("mission", "ls")
    j.check("mission ls says both names", "{} ({})".format(second, first) in done.stdout, done.stdout)

    # ---- the agent goes on with the name it was told ------------------------------------------
    done = j.volee("mission", "ask", first, "Add the line `two` at the end of trials/{}.txt and "
                   "commit only that file. Nothing else.".format(first))
    j.require("one more is asked under the first name", done.returncode == 0, done.stdout + done.stderr)
    j.require("it is done too", j.wait_unless_checked(
        lambda: asked(j, second) == ["done", "done"], 300, 2, session, lambda: halted(j, first)),
              card(j, second))
    j.check("by the same agent", listed(j)[first]["session_id"] == session
            and "two" in git("show", "mission/{0}:trials/{0}.txt".format(first)).stdout,
            git("log", "--oneline", "-3", "mission/" + first).stdout)
    j.require("it rests again", rests(j, first), listed(j).get(first))

    # ---- by a command, and across a restart ----------------------------------------------------
    ok, said = rename(j, second, second)
    j.check("the name it has is refused", not ok, said)
    ok, said = rename(j, second, third)
    j.require("volee mission rename does the same", ok, said)
    j.require("the daemon stops", j.stop_daemon())
    j.require("and starts again", j.start_daemon())
    j.check("the name held", j.wait(lambda: card(j, first).get("shown") == third, 30), card(j, first))
    j.check("the one in between still means it", card(j, second).get("name") == first, card(j, second))
    done = j.volee("launch", "worker", sandbox, second, "Nothing.", "--model", "haiku")
    j.check("and is not free for a new mission", done.returncode != 0
            and "mission/" + second not in git("branch").stdout, done.stdout + done.stderr)
    one.keys("J")
    j.check("the Journal has both changes", one.sees("renamed from", timeout=10), one.screen())
    one.keys("Escape")

    # ---- the end ---------------------------------------------------------------------------------
    j.require("the person merges its branch", git("merge", "-q", "--no-edit",
                                                    "mission/" + first).returncode == 0)
    done = j.volee("mission", "close", third)
    j.require("and closes it by its new name", done.returncode == 0, done.stdout + done.stderr)
    j.check("the report has that name", third in done.stdout, done.stdout)
    closed = [m for m in json.loads(j.volee("mission", "ls", "--all", "--json").stdout)
              if m["name"] == first]
    j.check("closed, it keeps it", len(closed) == 1 and closed[0].get("closed_on")
            and closed[0].get("shown") == third, closed)
    j.check("nothing of it is left", not os.path.exists(where)
            and set(j.sandbox.read_branches()) == before, sorted(j.sandbox.read_branches()))
    j.check("no session either", j.wait(lambda: first not in listed(j), 60), sorted(listed(j)))


if __name__ == "__main__":
    J.main("rename-mission", run, sandbox="gamma", description=__doc__)
