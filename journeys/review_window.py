"""The review window (`d` on finished work): a real change read as a pull request, by keyboard.

A real haiku worker, started in its own worktree (`claude -w`) of a throwaway repository,
commits one file. The journey then commits on that branch what a change holds: a test, code
changed in two places, a renamed file, a lock file, and leaves one file edited and not
committed. `d` opens the window at 200x60: the tree in reading order with its groups and its
counts, the lock file folded, the diff drawn by volee. `tab` goes file by file and `]` change
by change, `u` puts the old and the new on one line, `T` gives the plain tree, `t` the tree
where a folded file is opened, `D` the person's own diff tool (a script of the run), after
which the window is there again. At 100x30 the diff is alone, `t` shows the tree in its
place and `u` says why it stays in one column. What the window counts is what `git diff`
counts. Then `d` inside the window ends the review: three choices, with what is not read
and what is not committed said first; a refusal when the branch moved; nothing to report,
which makes the work leave To review; its return when what was not committed changes or when
a commit is added, `w` for what changed since; the confirmation of the merge, cancelled; the
approval taken back. Nothing is merged.

    python3 journeys/review_window.py
"""
import os
import re
import stat
import time

import journey as J

TASK = ("Create the file notes/{name} containing exactly one line: first. Then run "
        "`git add notes/{name}` and `git commit -m \"feat: add a note\"`. Do nothing else on "
        "your own initiative, whatever the result.")

APP = "".join("def step_{0}():\n    return {0}\n\n\n".format(n) for n in range(1, 13))
TEST = "from src.app import step_2\n\n\ndef test_step_2():\n    assert step_2() == 20\n"
NARROW = "too narrow for two columns: they need 160 columns, this screen has 100"


def run(j):
    repo = j.scratch_repository("shop")
    name = j.prefix + ".txt"
    worker = j.prefix + "-w"
    branch = "worktree-" + worker
    tree_dir = os.path.join(repo, ".claude", "worktrees", worker)
    marker = os.path.join(j.workdir, "diff-args")
    tool = os.path.join(j.workdir, "difftool.sh")
    J.write_text(tool, '#!/bin/sh\necho "$@" > "{}"\necho "STAND-IN DIFF TOOL"\nsleep 3\n'
                 .format(marker))
    os.chmod(tool, os.stat(tool).st_mode | stat.S_IEXEC)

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

    # What the worker starts from.
    write("src/app.py", APP, root=repo)
    write("src/old_name.py", "".join("line {}\n".format(n) for n in range(40)), root=repo)
    write("Cargo.lock", "one\n", root=repo)
    commit("start", cwd=repo)

    J.write_claude_json(j.claude_config, [j.workdir, os.path.realpath(repo)])
    j.config('diff = "{} {{base}} {{branch}} {{dir}}",\n'.format(tool))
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

    # ---- a change worth reading: a test, code in two places, a rename, a lock file
    write("tests/test_app.py", TEST)
    write("src/app.py", APP.replace("return 2\n", "return 20\n").replace("return 11\n", "return 110\n"))
    git("mv", "src/old_name.py", "src/new_name.py", cwd=tree_dir)
    write("Cargo.lock", "one\ntwo\nthree\n")
    commit("feat: scale two steps")
    write("src/loose.py", "not committed\n")
    shortstat = git("diff", "--shortstat", "main..." + branch).stdout
    added = int(re.search(r"(\d+) insertion", shortstat).group(1))
    removed = int(re.search(r"(\d+) deletion", shortstat).group(1))
    tip = git("rev-parse", "--short=7", branch).stdout.strip()

    # ---- 200x60: the tree beside the diff
    ui = j.interface(cols=200, rows=60)
    j.require("the interface shows the finished agent", ui.sees(agent.name, timeout=30))
    time.sleep(1)
    ui.keys("d")
    j.require("d opens the review window, with the tree in reading order",
              ui.sees("Review", "FILES", "in reading order", "TESTS · 1", timeout=20), ui.screen())
    ui.show("the review window at 200x60")
    j.check("the groups come in reading order, each with its count",
            ui.sees("TESTS · 1", "CODE · 2", "DOCUMENTATION · 1", "FOLDED · 1 · lock"),
            ui.screen())
    screen = ui.screen()
    order = [screen.find(title) for title in ("TESTS · 1", "CODE · 2", "DOCUMENTATION · 1", "FOLDED · 1")]
    j.check("tests first, the folded files last", -1 not in order and order == sorted(order), order)
    totals = "+{} −{}".format(added, removed)
    j.check("the frame counts what git diff counts: " + totals, totals in screen, shortstat)
    j.check("the first file read is the test, and its diff is drawn",
            ui.sees("tests/test_app.py", "def test_step_2():", "file 1 of 4"), ui.screen())
    j.check("it says what is edited and not committed, which is not in the change",
            ui.sees("1 file edited and not committed"), ui.screen())
    j.check("the bottom line names its keys, and the person's diff tool",
            ui.sees("tab next file", "] [ next, previous change", "u side by side",
                    "D your diff tool"), ui.screen())

    ui.keys("Tab")
    j.require("tab goes to the next file: the code",
              ui.sees("file 2 of 4", "change 1 of 2", "return 20"), ui.screen())
    ui.keys("]")
    j.check("] goes to the next change of the file", ui.sees("change 2 of 2", "return 110"),
            ui.screen())
    ui.keys("[")
    j.check("[ goes back to the one before", ui.sees("change 1 of 2"), ui.screen())
    ui.keys("]", "]")
    j.check("after the last change, ] goes on in the next file: the renamed one",
            ui.sees("file 3 of 4", "old_name.py → new_name.py"), ui.screen())
    ui.keys("BTab")
    j.check("shift+tab comes back to the file before", ui.sees("file 2 of 4"), ui.screen())

    ui.keys("u")
    j.require("u puts the old and the new side by side, and says which commit each is",
              ui.sees("before, at main │ after, at " + tip, "u one column"), ui.screen())
    ui.show("side by side at 200x60")
    j.check("the old line and the new one are on one line of the screen",
            any("return 2" in line and "return 20" in line.split("return 2", 1)[1]
                for line in ui.screen().splitlines()), ui.screen())
    ui.keys("u")
    j.check("u again gives one column back", ui.sees("u side by side")
            and ui.lacks("before, at main"), ui.screen())

    ui.keys("T")
    j.check("T gives every file by its path",
            ui.sees("plain tree", "T reading order") and ui.lacks("TESTS · 1"), ui.screen())
    ui.keys("T")
    j.check("T again gives the reading order back", ui.sees("in reading order", "TESTS · 1"),
            ui.screen())

    # ---- the tree by keyboard, and a folded file
    ui.keys("t")
    j.check("t goes to the tree", ui.sees("j k file", "t diff"), ui.screen())
    ui.keys("j", "j", "j")
    j.require("the lock file is folded, and says why",
              ui.sees("Folded: lock file", "shows its diff all the same"), ui.screen())
    ui.keys("Enter")
    j.check("↵ shows its diff all the same", ui.sees("Cargo.lock", "three", "tab next file")
            and ui.lacks("Folded: lock file"), ui.screen())

    # ---- the person's own diff tool
    ui.keys("D")
    j.check("D runs the person's diff tool with the base, the branch and the worktree",
            j.wait(lambda: os.path.exists(marker), 15)
            and J.read_text(marker).split()[:2] == ["main", branch],
            os.path.exists(marker) and J.read_text(marker))
    j.check("in its popup, over volee", ui.sees("STAND-IN DIFF TOOL"), ui.screen())
    j.require("the review is there again once the tool ends",
              ui.sees("FILES", "in reading order", "Cargo.lock", timeout=30), ui.screen())
    time.sleep(0.8)  # A key pressed right after a tool was meant for it: volee drops it.

    ui.keys("?")
    j.check("? lists the keys of the window", ui.sees("keys of the review", "any key closes"),
            ui.screen())
    ui.keys("x")
    j.check("any key closes them", ui.lacks("keys of the review"), ui.screen())
    ui.keys("Escape")
    j.check("esc closes the window", ui.lacks("in reading order") and ui.sees(agent.name),
            ui.screen())

    # ---- 100x30: the diff alone, the tree on a key
    # The windows of one tmux session have one size: the same interface is made smaller.
    small = ui
    j.tmux("resize-window", "-t", small.window, "-x", "100", "-y", "30")
    time.sleep(0.8)
    j.require("the interface, at 100x30, shows the agent", small.sees(agent.name, timeout=30))
    small.keys("d")
    j.require("d opens the window there too: the diff alone, the tree on t",
              small.sees("Review", "A test_app.py", "def test_step_2():", "t tree", timeout=20)
              and small.lacks("in reading order"), small.screen())
    small.show("the review window at 100x30")
    j.check("the bottom line offers no side by side there", "u side by side" not in small.screen(),
            small.screen())
    small.keys("u")
    j.check("u stays in one column and says why, with both widths", small.sees(NARROW),
            small.screen())
    small.keys("Tab")
    j.check("tab goes file by file there too", small.sees("file 2/4", "chg 1/2"), small.screen())
    small.keys("t")
    j.check("t shows the tree in the place of the diff",
            small.sees("TESTS · 1", "CODE · 2", "t diff") and small.lacks("return 20"),
            small.screen())
    small.show("the tree at 100x30")
    small.keys("t")
    j.check("t again gives the diff back", small.sees("return 20", "t tree"), small.screen())
    small.keys("q")
    j.check("q closes the window", small.lacks("t tree") and small.sees(agent.name),
            small.screen())
    j.check("the branch did not move while it was read",
            git("rev-parse", "--short=7", branch).stdout.strip() == tip)

    # ---- the review is ended where it is read: `d` inside the window
    def main_tip():
        return git("rev-parse", "main").stdout.strip()

    def one_more(path, subject):
        write(path, subject + "\n")
        git("add", path, cwd=tree_dir)
        done = git("commit", "-q", "-m", subject, cwd=tree_dir)
        j.require("the journey commits: " + subject, done.returncode == 0, done.stderr)
        return git("rev-parse", "--short=7", branch).stdout.strip()

    def reopen():
        ui.keys("Escape")
        time.sleep(1.5)
        ui.keys("d")
        return ui.sees("Review", "d end the review", timeout=20)

    j.tmux("resize-window", "-t", ui.window, "-x", "200", "-y", "60")
    time.sleep(0.8)
    before = main_tip()
    ui.keys("d")
    j.require("the window is open again at 200x60, and names the key that ends the review",
              ui.sees("FILES", "d end the review", timeout=20), ui.screen())
    ui.keys("d")
    j.require("d opens three choices, and says what is not read and what is not committed",
              ui.sees("End the review of " + agent.name, "1 Nothing to report",
                      "2 Nothing to report, and merge", "3 Send my remarks",
                      "not read, and that holds nothing",
                      "1 file is edited and not committed: src/loose.py",
                      "esc not yet"), ui.screen())
    ui.show("the three choices at 200x60")
    ui.keys("m")
    j.check("a letter typed by habit ends nothing", ui.sees("End the review of"), ui.screen())
    ui.keys("Escape")
    j.check("esc leaves the choices, and the review is still there",
            ui.lacks("End the review of") and ui.sees("FILES"), ui.screen())

    # The branch moves while the window shows the commit before: the daemon refuses.
    moved = one_more("notes/more.txt", "docs: one more note")
    ui.keys("d", "1")
    j.require("the daemon refuses a commit that is no longer the tip, in one line with its reason",
              ui.sees("Not approved", "the branch moved since you read it"), ui.screen())
    ui.show("a refusal of the daemon")
    j.check("and nothing was approved", ui.lacks("approved at"), ui.screen())

    # Read again: nothing to report, with a file that is not committed.
    j.require("the window, opened again, reads the new tip", reopen(), ui.screen())
    ui.keys("d", "1")
    j.require("nothing to report: the commit read is approved, and the work leaves To review",
              ui.sees("approved at " + moved, "the work left To review", "by you"), ui.screen())
    ui.show("approved")
    j.check("the top line no longer counts it to review", ui.lacks("1 to review"), ui.screen())
    ui.keys("d")
    j.check("approved, d offers the merge or to take the approval back",
            ui.sees("1 Merge it", "2 Take the approval back"), ui.screen())
    ui.keys("Escape")

    # What was not committed changes: the work comes back, and says why.
    write("src/loose.py", "not committed, and changed\n")
    j.require("the work is back in To review", ui.sees("1 to review", timeout=30), ui.screen())
    j.require("the window opens on it again", reopen(), ui.screen())
    j.check("its first line says why it came back",
            ui.sees("back:", "loose.py changed since you approved"), ui.screen())
    ui.show("back after an approval")

    # Nothing to report, and merge: the confirmation of m, and no other way to merge.
    ui.keys("d", "2")
    j.require("nothing to report, and merge: approved, then the confirmation of m",
              ui.sees("merge " + branch + " into main?", "y merge", "esc cancel", timeout=20),
              ui.screen())
    ui.show("the confirmation of the merge")
    ui.keys("Escape")
    j.check("esc cancels, and main did not move", main_tip() == before, main_tip())
    ui.keys("Escape")
    time.sleep(1)

    # One more commit after the approval: back, and w shows only what changed since.
    after = one_more("notes/last.txt", "docs: a last note")
    j.require("the work is back in To review after one more commit",
              ui.sees("1 to review", timeout=30), ui.screen())
    ui.keys("d")
    j.require("the window opens on what changed since the approval",
              ui.sees("back:", "1 commit since you approved " + moved,
                      "shown: what changed since your approval", "w the whole change",
                      timeout=20), ui.screen())
    j.check("only the file of that commit is there",
            ui.sees("last.txt", "1 file to read") and ui.lacks("TESTS · 1"), ui.screen())
    j.check("and the file to start with, which is not in it, is not advised",
            ui.lacks("start with"), ui.screen())
    ui.keys("r")
    j.check("r opens the things to ask on the AI review alone, and asks nothing",
            ui.sees("Explanation", "▸ 3 The review alone", "nothing leaves before",
                    timeout=20), ui.screen())
    ui.keys("Escape")
    j.check("esc goes back to the diff", ui.sees("d end the review", timeout=10), ui.screen())
    ui.keys("w")
    j.check("w shows the whole change again",
            ui.sees("start with test_app.py", "TESTS · 1", timeout=20),
            ui.screen())

    # Approve the new tip, then take the approval back.
    ui.keys("d", "1")
    j.require("the new tip is approved", ui.sees("approved at " + after, "by you"), ui.screen())
    ui.keys("d", "2")
    j.require("the approval is taken back, and the work is in To review again",
              ui.sees("The approval is taken back", timeout=20) and ui.sees("1 to review", timeout=30),
              ui.screen())
    j.check("nothing was merged by any of it", main_tip() == before, main_tip())
    ui.keys("Escape")


if __name__ == "__main__":
    J.main("review-window", run, description=__doc__)
