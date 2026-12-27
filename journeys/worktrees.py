"""Worktrees: the screen lists them, refuses to remove one in use, and tidies one that is free.

Two workers (haiku) are launched with `volee launch worker`, each in a worktree of the
sandbox: `wa` does nothing (its branch is empty), `wb` commits one file under trials/.
The Worktrees screen (`5`) shows both with their branch and the base. `c` on one whose
agent still runs is refused with the reason. A file git ignores in a worktree that could
go keeps it: the row and `c` say what it holds, and the file stays. After `Space a k` ends the agents: the empty
branch is a worktree that holds nothing and `c` removes it; the committed one is kept
until its work has landed, which the journey does as a person would, with
`git merge --no-ff`. Then `c`, `y` removes it, the branch stays, the row leaves and the
cursor stays on a row. Proved by git (worktree list, branches) and the disk.

    python3 journeys/worktrees.py
"""
import json
import os
import shutil
import time

import journey as J
from common import claude_line, listed, say_done, session_id, state, unfold


def rows(ui):
    """The rows of the Worktrees list on the screen."""
    found = []
    for line in ui.screen().splitlines():
        if "┃" in line:
            text = line.split("┃")[1].strip().lstrip("▸").strip()
            if text.startswith(("worktree-", "mission/")) or text.startswith("main "):
                found.append(text)
    return found


def row_of(ui, branch):
    """The row of `branch` in the Worktrees list, or ''. A long branch is cut there."""
    return next((row for row in rows(ui) if row.startswith(branch[:24])), "")


def selected_line(ui):
    """The text of the row the cursor is on in the Worktrees list, or ''."""
    for line in ui.screen().splitlines():
        # Only the view, right of the rail's frame: the rail has its own cursor.
        view = line.split("┃", 1)[1] if "┃" in line else ""
        if "▸" in view and ("worktree-" in view or "mission/" in view):
            return line
    return ""


def select(ui, branch):
    """Moves the cursor to the row of `branch`."""
    unfold(ui)
    ui.keys("g")
    for _ in range(8):
        if branch in selected_line(ui):
            return True
        ui.keys("j")
    return branch in selected_line(ui)


def end(j, ui, name):
    """Ends the agent `name` from the Tree: `Space a k`, then `y`."""
    ui.keys("1", "/")
    ui.type(name)
    ui.keys("Enter")
    ui.keys("Space", "a", "k")
    j.require("Space a k asks before it ends " + name, ui.sees("end " + name + "?"))
    time.sleep(1)  # A decision key is ignored for half a second after a window opens.
    ui.keys("y")
    j.require(name + " ends",
              j.wait(lambda: not listed(j).get(name, {"alive": False})["alive"], 60))
    ui.keys("Escape", "Escape")


def remove(j, ui, name, tree):
    """`c` then `y` on the row of `name`, and what follows."""
    branch = "mission/" + name
    j.require("the cursor goes to the row of " + name, select(ui, branch))
    ui.keys("c")
    j.check("c asks before it removes " + name, ui.sees("remove", timeout=5), ui.screen()[-600:])
    ui.show("c asked for " + name)
    time.sleep(1)
    ui.keys("y")
    j.check("the worktree of {} is gone from disk and from git".format(name),
            j.wait(lambda: not os.path.isdir(tree), 30)
            and tree not in j.sandbox.git("worktree", "list").stdout)
    j.check("its branch is kept", branch in j.sandbox.read_branches())
    ui.keys("Escape")  # The report: it names the branch that is kept.
    j.check("its row leaves the screen",
            j.wait(lambda: not any(branch in row for row in rows(ui)), 15), rows(ui))
    marks = [line for line in ui.screen().splitlines()
             if "┃" in line and "▸" in line.split("┃", 1)[1]]
    j.check("the cursor is on one row", len(marks) == 1, marks)


def run(j):
    sandbox = j.sandbox.path
    names = [j.prefix + "-wa", j.prefix + "-wb"]
    empty, commits = names
    tasks = ["Reply with the single word ok. Use no tool.",
             "Create the file trials/{0}.txt containing ok, then run git add trials/{0}.txt and "
             "git commit -m 'trial file' . Nothing else.".format(commits)]
    j.require("the journey's daemon starts", j.start_daemon())
    # A session of the person's own in the main checkout: while it runs, volee has an
    # agent to show, which the screens need (see the end of the journey).
    witness = j.agent("witness")
    ui = j.interface()
    j.require("the Tree is up", ui.sees("1 Tree"))
    for name, task in zip(names, tasks):
        j.window(["sh", "-c", '"$0" launch worker "$1" "$2" "$3" --model haiku --effort low; '
                  'sleep 600', j.command, sandbox, name, task], name="launcher")
        line = j.wait(lambda: claude_line(name), 90)
        j.require("a claude process runs under the name " + name, line)
        j.ids.append(session_id(line))
    j._write_allowed()
    trees = {name: os.path.join(sandbox, ".claude", "worktrees", name) for name in names}
    j.require("claude made both worktrees",
              j.wait(lambda: all(os.path.isdir(path) for path in trees.values()), 90))
    j.require("volee lists both as workers",
              j.wait(lambda: all(listed(j).get(n, {}).get("place") == "worker" for n in names), 90))
    j.require("the second worker committed its file",
              j.wait(lambda: j.sandbox.git("rev-list", "--count", "main..mission/" + commits)
                     .stdout.strip() == "1", 120, 2))
    j.require("and both agents rest", j.wait(
        lambda: all(state(listed(j).get(n)) == "idle" for n in names), 120, 2))

    # ---- the screen -------------------------------------------------------------
    ui.keys("5")
    j.require("the Worktrees screen lists both branches",
              ui.sees("WORKTREES", "mission/" + empty, "mission/" + commits, timeout=30))
    ui.show("worktrees")
    screen = ui.screen()
    j.check("it names the repository and its main checkout",
            j.sandbox.name in screen and "the main checkout" in screen)
    j.check("each worktree says why it stays: its agent is in it",
            all(n + " is in it" in screen for n in names))
    base = {n: (listed(j)[n].get("base"), listed(j)[n].get("base_source")) for n in names}
    j.check("volee found the base of both branches: main",
            all(b[0] == "main" for b in base.values()), base)
    guessed = any(b[1] == "guess" for b in base.values())
    j.check("the base is said to be a guess only when it is one",
            ("(guess)" in screen) == guessed, base)

    # ---- c on a worktree in use is refused ----------------------------------------
    for name in names:
        j.require("the cursor goes to the row of " + name, select(ui, "mission/" + name))
        ui.keys("c")
        j.check("c is refused, with the reason: " + name,
                ui.sees("Not removed: " + name + " is in it"))
    j.check("nothing was removed", all(os.path.isdir(t) for t in trees.values())
            and all("mission/" + n in j.sandbox.read_branches() for n in names))

    # ---- the agents end -------------------------------------------------------------
    say_done(j, commits)
    for name in names:
        end(j, ui, name)
    ui.keys("5")
    j.check("the worker's commit is not delivered: its worktree stays, and says why",
            ui.sees("mission/" + commits, "no proof that its work landed", timeout=30))
    ui.show("after Space a k")
    # Its agent ended, its commit did not land: the work is still to read, and the
    # worker is still in the rail (on its own, nobody is above it).
    ui.keys("3")
    j.check("the ended worker's unmerged work is still to read, and listed",
            ui.sees("to read, when you want", commits, timeout=20), ui.screen()[:1500])
    ui.keys("q", "5")  # From the Tree: a digit is an answer in Messages.
    j.require("the cursor goes to the row", select(ui, "mission/" + commits))
    ui.keys("c")
    j.check("c on it is refused: the work did not land",
            ui.sees("Not removed: no proof that its work landed"))

    # ---- the empty branch holds nothing: it can go -----------------------------------
    j.require("the empty worktree no longer says its agent is in it",
              ui.lacks(empty + " is in it", timeout=20))
    # Nobody is in it any more: it went into the group of the old ones, folded.
    unfold(ui)
    gone = ui.sees("mission/" + empty + "  ", "can go", timeout=10)
    j.check("a worktree whose branch holds nothing the base lacks can go",
            gone and "no proof" not in selected_row(ui, "mission/" + empty),
            selected_row(ui, "mission/" + empty))
    if gone:
        # Files git ignores make no difference to git: c must say them, and keep them.
        exclude = os.path.join(sandbox, ".git", "info", "exclude")
        before = J.read_text(exclude)
        lab = os.path.join(trees[empty], "vj-lab")
        try:
            J.write_text(exclude, (before or "") + "\nvj-lab/\n")
            os.makedirs(lab)
            J.write_text(os.path.join(lab, "results.db"), "12345")
            ui.keys("4", "5")
            j.check("its row now says which ignored files it holds",
                    ui.sees("it holds files git ignores", timeout=30),
                    selected_row(ui, "mission/" + empty))
            j.require("the cursor goes to the row", select(ui, "mission/" + empty))
            ui.keys("c")
            j.check("c is refused and says what, how many and what to do",
                    ui.sees("vj-lab/ (1 file, 5 B)", "Move or delete them"), ui.screen()[-900:])
            ui.show("c on a worktree with ignored files")
            j.check("the file is still there", os.path.exists(os.path.join(lab, "results.db")))
            ui.keys("Escape")
        finally:
            if os.path.isdir(lab):
                shutil.rmtree(lab)
            if before is None:
                os.remove(exclude)
            else:
                J.write_text(exclude, before)
        ui.keys("4", "5")
        j.require("without them it can go again", ui.sees("mission/" + empty + "  ", "can go", timeout=30))
        remove(j, ui, empty, trees[empty])

    # ---- the work lands, as a person does it: then c removes the worktree -------------
    done = j.sandbox.git("-c", "user.name=journey", "-c", "user.email=journey@example.invalid",
                         "merge", "--no-ff", "-m", "merge " + commits, "mission/" + commits)
    j.require("the person merges the branch into main", done.returncode == 0,
              done.stdout + done.stderr)
    ui.keys("4", "5")
    j.check("its row now says it can go, with the proof",
            ui.sees("can go: merged into main", timeout=30), selected_row(ui, "mission/" + commits))
    ui.show("after the merge")
    remove(j, ui, commits, trees[commits])
    ui.show("after c")
    ui.keys("4")
    j.check("the Journal says it was removed and the branch kept",
            ui.sees("Removed the worktree", "is kept", timeout=15))

    # ---- with no agent left, the views still show themselves ---------------------------
    end(j, ui, witness.name)
    ui.keys("5")
    j.check("with no agent at all, the Worktrees screen is still the Worktrees screen",
            ui.sees("WORKTREES", timeout=20) and "no agent yet" not in ui.screen(),
            ui.screen()[:800])
    for key, title in (("3", "Messages"), ("4", "Journal")):
        ui.keys(key)
        j.check("and so is " + title, ui.sees(title.upper(), timeout=10)
                and "no agent yet" not in ui.screen())
        if key == "3":
            ui.keys("q")  # The Tree: a digit is an answer in Messages.
    added = j.volee("repos", "add", sandbox)
    ui.keys("4", "5")  # The list is read again when the view is opened.
    j.check("the repository is known only through agents: listed by `repos add` it stays",
            added.returncode == 0 and ui.sees("the main checkout", timeout=30),
            added.stdout + added.stderr + ui.screen()[:1200])
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


def selected_row(ui, branch):
    """The line of the screen that shows `branch`."""
    return next((line.split("┃")[1].strip() for line in ui.screen().splitlines()
                 if branch in line and "┃" in line), "")


if __name__ == "__main__":
    J.main("worktrees", run, sandbox="beta", description=__doc__)
