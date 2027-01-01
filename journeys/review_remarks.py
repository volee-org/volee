"""A remark written in the review window is a draft until `s` sends it, and `s` asks first.

A real haiku worker, started in its own worktree (`claude -w`) of a throwaway repository,
commits one file. The journey then commits on that branch a test and code in two files.
`d` opens the review window. `c` on a line that was removed opens the box of a remark: every key typed there
is a letter of it (`q` and `s` too), and enter keeps it as a draft, in the file of the
branch in volee's state, for the person alone. `C` writes one on the whole change, kept by
`esc`. Nothing has reached the agent: its transcript has neither. `s` shows the one fix
request both make, numbered, word for word, and asks; `esc` there sends nothing, and the
drafts are still there when the window is opened again, at 100x30: `s` shows the same
request there, and its third choice is not yet. `s` then enter sends them: volee says they
were delivered, the agent's transcript has both with their numbers, and the file says they
are sent. `s` again has nothing to send. The database is the one 0.32.0 wrote. Nothing is
merged.

    python3 journeys/review_remarks.py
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
        """The remarks volee keeps for the branch, and the file they are in."""
        names = sorted(os.listdir(reviews)) if os.path.isdir(reviews) else []
        files = [n for n in names if n.endswith(".json")]
        if not files:
            return [], None
        file = os.path.join(reviews, files[0])
        return json.loads(J.read_text(file)).get("remarks", []), file

    def states():
        return [(remark.get("number"), remark.get("state")) for remark in kept()[0]]

    def heard(*words):
        """Whether the agent received every one of `words`: its transcript has them."""
        text = str(agent.transcript())
        return all(word in text for word in words)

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
    token = "rk" + j.prefix.replace("-", "")
    first = "Why 20 here, q s and not 2? " + token + "a"
    second = "Say in the README what a step is. " + token + "b"

    # ---- 200x60: c writes a remark on a line, kept as a draft
    ui = j.interface(cols=200, rows=60)
    j.require("the interface shows the finished agent", ui.sees(agent.name, timeout=30))
    review(ui)
    j.require("d opens the review window on the first file",
              ui.sees("Review", "4 files to read", "A tests/test_app.py", "c remark", timeout=20),
              ui.screen())
    j.check("no remark yet: nothing to send is written", ui.lacks("to send"), ui.screen())
    # The first file is all new: `]` goes on to the first change of the next one, a line
    # that was removed, counted in the old file.
    ui.keys("]")
    j.require("] goes to the next change, in the next file",
              ui.sees("M src/app.py", "file 2 of 4"), ui.screen())
    ui.keys("c")
    j.require("c opens the box of a remark on the line under the cursor",
              ui.sees("New remark · src/app.py:6, as it was", "Nothing reaches the agent",
                      "↵ keep the draft"), ui.screen())
    ui.type(first)
    j.require("every key typed is a letter of it: q and s close and send nothing",
              ui.sees(first, "New remark · src/app.py:6, as it was"), ui.screen())
    ui.show("a remark being written at 200x60")
    ui.keys("Enter")
    j.require("enter keeps it as a draft, and says that nothing left",
              ui.sees("Remark 1 kept as a draft", "1 remark to send", "v lists them", "✎"),
              ui.screen())
    # The list of the remarks is with the whole request, on `v`.
    ui.keys("v")
    j.check("v lists the remarks under the request: this one, a draft",
            ui.sees("REMARKS · 1", "1 src/app.py:6", "draft"), ui.screen())
    ui.keys("Escape")
    j.require("esc closes that list, and the review is still there",
              ui.lacks("REMARKS · 1") and ui.sees("1 remark to send"), ui.screen())
    remarks, file = j.wait(lambda: len(kept()[0]) == 1 and kept(), 10) or kept()
    line = remarks[0].get("anchor", {}) if remarks else {}
    j.check("the daemon keeps it in the file of the branch: a draft, on that line, quoted",
            len(remarks) == 1 and remarks[0].get("state") == "draft"
            and remarks[0].get("text") == first and line.get("on") == "line"
            and line.get("path") == "src/app.py" and line.get("side") == "old"
            and line.get("line") == 6 and "return 2" in line.get("quoted", ""), remarks)
    j.check("that file is for the person alone",
            file and stat.S_IMODE(os.stat(file).st_mode) == 0o600
            and stat.S_IMODE(os.stat(reviews).st_mode) == 0o700, file)

    ui.keys("C")
    j.require("C opens one on the whole change", ui.sees("New remark · the whole change"),
              ui.screen())
    ui.type(second)
    ui.keys("Escape")
    j.require("esc keeps the draft too",
              ui.sees("Remark 2 kept as a draft", "2 remarks to send", "v lists them"),
              ui.screen())
    ui.keys("v")
    j.check("v lists both", ui.sees("REMARKS · 2", "2 the whole change", "draft"), ui.screen())
    ui.keys("Escape")
    j.check("both are drafts", j.wait(lambda: states() == [(1, "draft"), (2, "draft")], 10),
            states())
    j.check("nothing reached the agent: its transcript has neither, and it rests",
            not heard(token + "a") and not heard(token + "b") and agent.resting())

    # ---- s shows what leaves and asks first
    ui.keys("s")
    j.require("s shows the one fix request, numbered, word for word, and asks",
              ui.sees("Send 2 remarks to " + agent.name, "word for word", "2 remarks on your work",
                      "1. src/app.py:6 (as it was before your change)", first, "2. The whole change", second,
                      "▸ 1 Send both", "3 Not yet", "Nothing leaves before your yes",
                      timeout=20), ui.screen())
    ui.show("what would leave, at 200x60")
    time.sleep(2)
    j.check("showing it sent nothing", not heard(token + "a") and states() == [(1, "draft"), (2, "draft")],
            states())
    ui.keys("Escape")
    j.require("esc there is not yet: nothing leaves, the window stays",
              ui.sees("Not sent: 2 remarks stay drafts", "2 remarks to send")
              and ui.lacks("word for word"), ui.screen())
    ui.keys("Escape")
    j.require("esc closes the window", ui.lacks("in reading order") and ui.sees(agent.name),
              ui.screen())

    # ---- 100x30: opened again, the drafts are there; not yet, then the yes
    # The windows of one tmux session have one size: the same interface is made smaller.
    j.tmux("resize-window", "-t", ui.window, "-x", "100", "-y", "30")
    time.sleep(0.8)
    j.require("the interface, at 100x30, shows the agent", ui.sees(agent.name, timeout=30))
    review(ui)
    j.require("opened again, the drafts are there: the daemon keeps them",
              ui.sees("Review", "2 remarks to send", timeout=20), ui.screen())
    j.check("still nothing reached the agent", not heard(token + "a") and not heard(token + "b"))
    ui.keys("s")
    j.require("s shows the same request there, and asks",
              ui.sees("Send 2 remarks to " + agent.name, "1. src/app.py:6 (as it was before your change)", first,
                      "2. The whole change", second, "▸ 1 Send both", timeout=20), ui.screen())
    ui.show("what would leave, at 100x30")
    ui.keys("3")
    ui.keys("Enter")
    j.require("the third choice is not yet",
              ui.sees("Not sent: 2 remarks stay drafts") and ui.lacks("word for word"),
              ui.screen())
    j.check("and both are drafts still", states() == [(1, "draft"), (2, "draft")], states())

    ui.keys("s")
    j.require("s asks again", ui.sees("▸ 1 Send both", "word for word", timeout=20), ui.screen())
    ui.keys("Enter")
    j.require("enter on the first choice sends them, and volee says they were delivered",
              ui.sees("2 remarks sent as one fix request", "Fix request delivered", timeout=90),
              ui.screen())
    ui.show("after the send")
    j.check("the agent received one request with both, numbered: its transcript has them",
            j.wait(lambda: heard(token + "a", token + "b", "2 remarks on your work at",
                                 "1. src/app.py:6 (as it was before your change)", "2. The whole change"), 90, 1))
    j.check("the file says both are sent, with when",
            j.wait(lambda: states() == [(1, "sent"), (2, "sent")], 10)
            and all(remark.get("sent_at") for remark in kept()[0]), kept()[0])
    j.check("nothing is left to send on the first line", ui.lacks("to send"), ui.screen())
    ui.keys("s")
    j.check("s again has nothing to send, and says so",
            ui.sees("There is no remark to send") and ui.lacks("word for word"), ui.screen())
    j.check("the database is as 0.32.0 left it: its schema did not move", schema() == before,
            (before, schema()))

if __name__ == "__main__":
    J.main("review-remarks", run, description=__doc__)
