"""The demo: `volee demo`, and `D` on the empty tree.

The interface on invented agents. It answers its keys (y a n r, a question, finished work
read, reviewed and merged, `+`, `X`, `x`, the worktrees, `T`), and it writes nothing
anywhere: the files of the journey's home, configuration and state are the same after
as before, and no daemon was asked anything. `q` leaves.

No agent, no sandbox, no model.

    python3 journeys/demo.py
"""
import hashlib
import os
import time

import journey as J


def digest(path):
    with open(path, "rb") as file:
        return hashlib.sha256(file.read()).hexdigest()[:12]


def tree(*roots):
    """Every file under `roots` with its content's print, and every directory: what
    'nothing was written' is compared with."""
    found = {}
    for root in roots:
        if os.path.isfile(root):
            found[root] = digest(root)
            continue
        for directory, folders, files in os.walk(root):
            found[directory + "/"] = ""
            for name in files:
                if name == "maintenance.lock":
                    continue  # git's own background maintenance, after the journey's commit.
                path = os.path.join(directory, name)
                if os.path.islink(path):
                    found[path] = "link"
                else:
                    found[path] = digest(path)
    return found


def select(ui, name):
    """Selects an agent by its name: the All view, filtered, then back to the tree."""
    ui.keys("2")
    ui.keys("/")
    ui.type(name)
    ui.keys("Enter")
    return ui.sees(name)


def scenes(j, opened, label, back=None):
    """Plays the demo through `opened()`, which gives a window on a fresh demo."""

    def check(what, passed, seen=""):
        return j.check("{}: {}".format(label, what), passed, seen)

    def leave(ui, what="q leaves"):
        """q leaves the demo: the process ends, or the real screen it was opened from is back."""
        ui.keys("q")
        if back:
            check(what + ", and the real (empty) tree is back", ui.sees(back), ui.screen()[-300:])
            ui.keys("q")
        return check(what.replace("leaves", "ends the interface"), ui.sees("volee-ended 0"),
                     ui.screen()[-200:])

    # ---- a permission: y, a, n, r ----------------------------------------------------
    ui = opened()
    check("it opens on the permission of refunds-api, as a demo",
          ui.card("DEMO · invented agents", "refunds-api", "make migrate", "y allow once"),
          ui.screen()[-500:])
    ui.keys("y")
    check("y allows once: the agent works on", ui.lacks("y allow once") and j.wait(
        lambda: any("refunds-api" in line and "working" in line
                    for line in ui.screen().splitlines()), 10), ui.screen()[-900:])
    ui.keys("4")
    check("the journal says it", ui.sees("Allowed: Bash: make migrate"))
    leave(ui)

    for key, said in (("a", "Always allowed: Bash: make migrate"), ("n", "Denied: Bash: make migrate")):
        ui = opened()
        ui.card("y allow once")
        ui.keys(key)
        ui.keys("4")
        check("{} is written in the journal as {!r}".format(key, said), ui.sees(said))
        leave(ui)

    ui = opened()
    ui.card("y allow once")
    ui.keys("r")
    check("r asks for a reason", ui.sees("deny with a reason", "Claude reads this as the reason"))
    ui.type("not now")
    ui.keys("Enter")
    ui.keys("4")
    check("the reason is sent and the denial is journaled", ui.sees("Denied: Bash: make migrate"),
          ui.screen()[-400:])
    leave(ui)

    # ---- a question -------------------------------------------------------------------
    ui = opened()
    ui.card("y allow once")
    check("search-spike can be selected", select(ui, "search-spike"))
    ui.keys("o")
    check("o opens its question", ui.sees("search-spike asks", "Which search index should I try first?",
                                           "A search server"))
    time.sleep(1)  # No key decides in the first half second.
    ui.keys("2")
    ui.keys("Enter")
    check("an answer is sent: the question is gone", ui.lacks("search-spike asks"))
    leave(ui)

    # ---- finished work: read, review, merge ---------------------------------------------
    ui = opened()
    ui.card("y allow once")
    select(ui, "docs-fix")
    ui.keys("o")
    check("o reads what came of it, with what can come next",
          ui.sees("The link checker ran and passed", "NEXT", "Close the mission"))
    ui.keys("r")
    check("r shows the work with its review",
          ui.sees("SUMMARY", "RISK LOW", "AI REVIEW", "points at the page"))
    ui.keys("m")
    check("m asks before merging", ui.sees("merge docs-fix into main?", "y merge"))
    ui.keys("y")
    check("y merges (in the demo only)", ui.sees("Merged docs-fix into main."))
    ui.keys("Escape")
    leave(ui)

    # ---- + : a new worker -----------------------------------------------------------------
    ui = opened()
    ui.card("y allow once")
    ui.keys("Space", "a", "w")
    check("+ opens the dialog", ui.sees("new mission", "agents", "a coordinator", "WILL RUN"))
    ui.type("Show the empty state")
    name = ui.sees("empty-state", "from your words")
    check("it takes its name from the words", name, ui.screen()[-900:])
    ui.keys("Enter")
    check("a worker appears and nothing is started",
          ui.sees("empty-state is at work in the demo.", "Nothing was started on this machine."))
    ui.keys("Escape")
    leave(ui)

    # ---- X, x ----------------------------------------------------------------------------------
    ui = opened()
    ui.card("y allow once")
    ui.keys("Space", "a", "k")
    check("X asks before ending an agent", ui.sees("end refunds-api?", "y end"))
    ui.keys("y")
    check("y ends it, and says its worktree and branch stay", ui.sees("worktree and branch stay"))
    ui.keys("Escape")
    # The selection left the ended agent for what waits for the person; x needs one of
    # the mission's own agents.
    check("refunds-web, a worker of the mission, can be selected again", select(ui, "refunds-web"))
    ui.keys("Space", "a", "c")
    check("x refuses to close a mission with an agent that works, and says why",
          ui.sees("close mission refunds", "Not closed, nothing changed", "refunds-web is working"),
          ui.screen()[-600:])
    ui.keys("Escape")
    leave(ui)

    # ---- worktrees, themes -------------------------------------------------------------------------
    ui = opened()
    ui.card("y allow once")
    ui.keys("5")
    check("5 lists the worktrees with what can go", ui.sees("WORKTREES · 1 can go", "▾ docs-fix"))
    lines = ui.screen().splitlines()
    first = lambda words: next((n for n, line in enumerate(lines) if words in line), -1)
    check("the worktrees of the mission are under it",
          0 <= first("▾ docs-fix") < first("▾ refunds"), ui.screen()[-600:])
    ui.keys("C")
    check("C names what goes, and what stays with the reason",
          ui.sees("GOES", "old-links", "STAYS", "an agent is in it"))
    ui.keys("y")
    check("C then y removes the worktree in the demo", ui.lacks("old-links"), ui.screen()[-500:])
    ui.keys("Escape")
    ui.keys("Space", "u", "t")
    check("T lists the themes", ui.sees("Catppuccin Mocha", "Gruvbox Dark", "keep"))
    ui.keys("Down")
    ui.keys("Escape")
    check("esc closes the themes", ui.lacks("Gruvbox Dark"))
    leave(ui, "q leaves the demo")


def run(j):
    scratch = j.scratch_repository("work")
    watched = [j.home, j.config_dir, j.state_dir, scratch]
    # `config()` wrote a config.lua at the start: a person's first demo has none to read.
    os.remove(j.config_file)
    before = tree(*[path for path in watched if os.path.exists(path)])

    scenes(j, lambda: j.interface("demo", cols=100, rows=30), "volee demo")
    after = tree(*[path for path in watched if os.path.exists(path)])
    j.check("volee demo wrote nothing: home, configuration, state and repository are the same",
            before == after,
            sorted(set(before) ^ set(after) | {p for p in before if p in after and before[p] != after[p]}))
    j.check("and no daemon was started", not os.path.exists(j.socket)
            and "not running" in j.volee("daemon", "status").stdout)

    # ---- D on the empty tree --------------------------------------------------------------------------
    j.config()
    j.require("a daemon of the journey starts", j.start_daemon())
    held = tree(j.home, scratch, j.config_file)
    repos = os.path.join(j.config_dir, "repos.json")

    def from_empty_tree():
        ui = j.interface(cols=100, rows=30)
        j.require("the tree is empty", ui.sees("no agent yet", "demo", timeout=30))
        ui.keys("Space", "u", "d")
        return ui

    scenes(j, from_empty_tree, "D on the empty tree", back="no agent yet")
    j.check("D wrote nothing: home, repository and config.lua are the same",
            tree(j.home, scratch, j.config_file) == held)
    j.check("the daemon was told nothing: no event, no agent, no mission, no repository list",
            j.events() == [] and j.volee("ls", "--json").stdout.strip() in ("[]", "")
            and not os.path.exists(repos))
    time.sleep(0.5)
    j.check("and the demo never reached the repository: its branches are as they were",
            j.run(["git", "-C", scratch, "branch", "--list"], env=j.person).stdout.split() == ["*", "main"])


if __name__ == "__main__":
    J.main("demo", run, description=__doc__)
