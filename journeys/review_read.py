"""A file marked read in the review window stays read until it changes, and only then.

A real haiku worker, started in its own worktree (`claude -w`) of a throwaway repository,
commits one file. The journey then commits on that branch a test and code in two files.
`d` opens the review window; `space` marks the test read, `tab` and `space` the next file:
the tree shows a `✓` beside each and the first line counts them, "2 of 4 files read". The
window is closed and opened again, then the daemon is stopped and started again: both are
still read, since the marks are in a file of volee's state, for the person alone, and not in
the window. A commit that changes one of the two files makes its mark fall, and leaves the
other. `space` on a read file takes its mark away. At 100x30 the same count is written
short, and `space` in the tree marks the file under the cursor. The database is the one
0.32.0 wrote: its schema did not move. Nothing is merged.

    python3 journeys/review_read.py
"""
import json
import os
import sqlite3
import stat
import time

import journey as J

TASK = ("Create the file notes/{name} containing exactly one line: first. Then run "
        "`git add notes/{name}` and `git commit -m \"feat: add a note\"`. Do nothing else on "
        "your own initiative, whatever the result.")

APP = "".join("def step_{0}():\n    return {0}\n\n\n".format(n) for n in range(1, 7))
TEST = "from src.app import step_2\n\n\ndef test_step_2():\n    assert step_2() == 20\n"


def run(j):
    repo = j.scratch_repository("shop")
    name = j.prefix + ".txt"
    worker = j.prefix + "-w"
    branch = "worktree-" + worker
    tree_dir = os.path.join(repo, ".claude", "worktrees", worker)
    reviews = os.path.join(j.state_dir, "reviews")

    def git(*args, cwd=None):
        return j.run(["git", "-C", cwd or repo, *args], env=j.env)

    def write(path, content, root=None):
        full = os.path.join(root or tree_dir, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        J.write_text(full, content)

    def commit(subject, cwd=None):
        git("add", "-A", cwd=cwd or tree_dir)
        done = git("commit", "-q", "-m", subject, cwd=cwd or tree_dir)
        j.require("the journey commits: " + subject, done.returncode == 0, done.stderr)

    def kept():
        """The files of marks in volee's state, and what the first one holds."""
        names = sorted(os.listdir(reviews)) if os.path.isdir(reviews) else []
        files = [n for n in names if n.endswith(".json")]
        read = json.loads(J.read_text(os.path.join(reviews, files[0]))) if files else {}
        return names, read

    def review(pane):
        """`d`, once the screen is still: volee drops a key typed right after something
        arrived on it (an advice, a count that moved), as it is meant to."""
        pane.still()
        pane.keys("d")

    def schema():
        database = os.path.join(j.state_dir, "volee.db")
        with sqlite3.connect("file:{}?mode=ro".format(database), uri=True) as db:
            return db.execute("pragma user_version").fetchone()[0]

    # What the worker starts from.
    write("src/app.py", APP, root=repo)
    write("src/other.py", "def other():\n    return 1\n", root=repo)
    commit("start", cwd=repo)

    J.write_claude_json(j.claude_config, [j.workdir, os.path.realpath(repo)])
    j.config()
    j.require("the journey's daemon starts", j.start_daemon())
    j.sandbox = type("Place", (), {"path": repo})()
    try:
        agent = j.agent("w", TASK.format(name=name), mode="acceptEdits",
                        extra=["-w", worker, "--allowedTools", "Bash"])
    finally:
        j.sandbox = None

    def commits():
        return git("log", "--format=%s", "main.." + branch).stdout.splitlines()

    j.require("the worker commits on its own branch", j.wait(commits, 150, 1), commits())
    j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))

    write("tests/test_app.py", TEST)
    write("src/app.py", APP.replace("return 2\n", "return 20\n"))
    write("src/other.py", "def other():\n    return 2\n")
    commit("feat: scale a step")
    before = schema()

    # ---- 200x60: space marks, the tree and the first line say it
    ui = j.interface(cols=200, rows=60)
    j.require("the interface shows the finished agent", ui.sees(agent.name, timeout=30))
    review(ui)
    j.require("d opens the review window: four files to read, none read",
              ui.sees("Review", "4 files to read", "○ A test_app.py", "space read", timeout=20),
              ui.screen())
    j.check("nothing is kept before a file is marked", kept()[0] == [], kept()[0])

    ui.keys("Space")
    j.require("space marks the file shown read: a sign in the tree, a count on the first line",
              ui.sees("✓ A test_app.py", "1 of 4 files read", "space not read"), ui.screen())
    ui.keys("Tab", "Space")
    j.require("tab then space marks the next one",
              ui.sees("✓ M app.py", "2 of 4 files read", "file 2 of 4"), ui.screen())
    ui.show("two files read at 200x60")
    j.check("the two others are not", ui.sees("○ M other.py", "○ A " + name), ui.screen())

    names, read = j.wait(lambda: len(kept()[1].get("marks", [])) == 2 and kept(), 10) or kept()
    j.check("the daemon keeps them in one file of its state, by repository and branch",
            len(names) == 1 and read.get("branch") == branch
            and os.path.realpath(read.get("root", "")) == os.path.realpath(repo)
            and sorted(m["path"] for m in read.get("marks", [])) == ["src/app.py", "tests/test_app.py"],
            (names, read))
    mode = lambda path: stat.S_IMODE(os.stat(path).st_mode)
    j.check("that file and its folder are for the person alone",
            names and mode(reviews) == 0o700 and mode(os.path.join(reviews, names[0])) == 0o600,
            names and (oct(mode(reviews)), oct(mode(os.path.join(reviews, names[0])))))
    j.check("the database is as 0.32.0 left it: its schema did not move", schema() == before,
            (before, schema()))

    # ---- closed and opened again, then with another daemon
    ui.keys("Escape")
    j.require("esc closes the window", ui.lacks("in reading order") and ui.sees(agent.name),
              ui.screen())
    review(ui)
    j.require("opened again, the two files are still read",
              ui.sees("✓ A test_app.py", "✓ M app.py", "2 of 4 files read", timeout=20), ui.screen())
    ui.keys("Escape")
    ui.keys("q")
    j.require("the daemon stops", j.stop_daemon())
    j.require("and starts again", j.start_daemon())
    # An interface of its own for the new daemon: a key typed while the old one finds it
    # again would be a key for nobody.
    ui = j.interface(cols=200, rows=60)
    j.require("a new interface finds the agent", ui.sees(agent.name, "finished", timeout=40),
              ui.screen())
    review(ui)
    j.require("after another daemon, they are still read",
              ui.sees("✓ A test_app.py", "✓ M app.py", "2 of 4 files read", timeout=30), ui.screen())
    ui.keys("Escape")
    j.require("esc closes it", ui.lacks("in reading order"), ui.screen())

    # ---- a file that changes is to read again
    write("src/app.py", APP.replace("return 2\n", "return 200\n"))
    commit("fix: scale it more")
    review(ui)
    j.require("a commit that changes one of them makes its mark fall, and leaves the other",
              ui.sees("✓ A test_app.py", "○ M app.py", "1 of 4 files read", timeout=20),
              ui.screen())
    ui.show("after a commit in a file that was read")
    ui.keys("Space")
    j.check("space on a read file takes its mark away",
            ui.sees("○ A test_app.py", "4 files to read", "space read"), ui.screen())
    ui.keys("Space")
    j.check("and space again marks it", ui.sees("✓ A test_app.py", "1 of 4 files read"),
            ui.screen())
    ui.keys("Escape")

    # ---- 100x30: the count written short, and space in the tree
    # The windows of one tmux session have one size: the same interface is made smaller.
    small = ui
    j.tmux("resize-window", "-t", small.window, "-x", "100", "-y", "30")
    time.sleep(0.8)
    j.require("the interface, at 100x30, shows the agent", small.sees(agent.name, timeout=30))
    review(small)
    j.require("the window there says the same count, written short",
              small.sees("Review", "1 of 4 read", "space not read", timeout=20), small.screen())
    small.show("one file read at 100x30")
    small.keys("t")
    j.require("t shows the tree, with the sign of each file",
              small.sees("✓ A test_app.py", "○ M app.py", "j k file"), small.screen())
    small.keys("j")
    small.keys("Space")
    j.check("space in the tree marks the file under the cursor",
            small.sees("✓ M app.py", "2 of 4 read"), small.screen())
    small.keys("q")
    j.check("q closes the window", small.lacks("j k file") and small.sees(agent.name),
            small.screen())
    other = j.interface(cols=200, rows=60)  # tmux gives a new window its first size back
    j.require("another interface shows the agent", other.sees(agent.name, timeout=30))
    review(other)
    j.check("another interface finds the marks too: they are with the daemon",
            other.sees("✓ M app.py", "2 of 4 files read", timeout=20), other.screen())


if __name__ == "__main__":
    J.main("review-read", run, description=__doc__)
