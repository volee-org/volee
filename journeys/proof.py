"""The proof: what the declared check proves of the work that is delivered (ADR 0079, 5.4).

The repository declares its check. Three real haiku workers, each in a worktree of its own:
one runs the check and commits what it ran on, one changes a file after the check, one never
runs it. volee, which runs nothing, says `tested on this result`, `changed since the test`
and `never tested`: in the window of finished work, above the merge key, in `volee ls`, and
on the line of each work in To review, at three sizes.
Proved by the stored hook events and by git, never by what an agent says.

    python3 journeys/proof.py
"""
import json
import re
import time

import common as C
import journey as J

MAKE = "Create the file trials/{name} containing exactly one line: first. "
RUN = ("Then run exactly this command, alone, in one Bash call, from the folder you are in, "
       "with nothing before or after it: `{check}`. ")
COMMIT = ("Then run `git add trials/{name}` and then `git commit -m \"feat: add the first "
          "line\"`, each alone in one Bash call. ")
END = "Do nothing else on your own initiative, whatever the result, and run no other command."
TESTED = MAKE + RUN + COMMIT + END
CHANGED = (MAKE + RUN + "Then append a second line, second, to trials/{name} with your edit "
           "tool. " + COMMIT + END)
# Other words in the file: the same files as a work that was tested are tested, whoever made them.
NEVER = MAKE.replace("first", "other") + COMMIT + END


def run(j):
    name = j.prefix + "-proof.txt"
    check = "test -f trials/" + name
    # The person answered the question of this version: it is not over the screen.
    j.config('practice = "propose",\nrepos = {{ [{}] = {{ path = {}, check = {} }} }},\n'.format(
        json.dumps(j.sandbox.name), json.dumps(j.sandbox.path), json.dumps(check)))
    j.require("the journey's daemon starts", j.start_daemon())
    said = j.volee("repos", "check", j.sandbox.name)
    j.check("volee repos check prints the declared check", check in said.stdout,
            said.stdout + said.stderr)
    git = j.sandbox.git

    def worker(label, task):
        return j.agent(label, task.format(name=name, check=check), mode="acceptEdits",
                       extra=["-w", j.prefix + "-" + label, "--allowedTools", "Bash"])

    def commits(label):
        branch = "worktree-" + j.prefix + "-" + label
        return git("log", "--format=%s", "main.." + branch).stdout.splitlines()

    def ran(agent):
        return [call for call in agent.tool_calls("Bash") if check in str(call)]

    def proof(agent):
        rows = json.loads(j.volee("ls", "--json").stdout or "[]")
        mine = [row for row in rows if row.get("name") == agent.name]
        return (mine[0].get("proof") or {}) if mine else {}

    def says(agent, word):
        return j.wait(lambda: proof(agent).get("says", "").startswith(word), 60, 1)

    # Tested: the check, then a commit of exactly what it ran on.
    tested = worker("t", TESTED)
    ui = j.interface()
    j.require("the first worker commits", j.wait(lambda: commits("t"), 120, 1), commits("t"))
    j.require("and finishes its turn", j.wait(tested.resting, 90, 1))
    j.require("it ran the declared check, as its transcript says",
              len(ran(tested)) >= 1, tested.tool_calls("Bash"))
    j.check("volee says: tested on this result", says(tested, "tested on this result"),
            proof(tested))
    listed = j.volee("ls").stdout
    j.check("volee ls says it beside the state", ", tested on this result" in listed, listed)
    C.show(ui, "To review")
    j.require("To review shows the finished work",
              ui.sees("1 to review", tested.name, timeout=30))
    C.back(ui)
    ui.keys("o")
    j.check("o: the window of finished work has the proof, said as seen and never run",
            ui.sees("PROOF", "never run by volee", "tested on this result", check, timeout=40))
    ui.show("the finished work, tested")
    ui.keys("m")
    j.check("m: the proof is above the merge key",
            ui.sees("tested on this result", "y merge", timeout=15))
    ui.show("the merge window, tested")
    ui.keys("Escape")
    ui.keys("Escape")

    # Changed: a file moves between the check and the commit.
    changed = worker("c", CHANGED)
    j.require("the second worker commits", j.wait(lambda: commits("c"), 150, 1), commits("c"))
    j.require("and finishes its turn", j.wait(changed.resting, 90, 1))
    j.require("it ran the declared check too", len(ran(changed)) >= 1,
              changed.tool_calls("Bash"))
    lines = git("show", "worktree-" + j.prefix + "-c:trials/" + name).stdout.split()
    j.require("and what it commits is not what the check ran on: two lines",
              lines == ["first", "second"], lines)
    j.check("volee says: changed since the test", says(changed, "changed since the test"),
            proof(changed))
    j.check("and how many files differ", "1 file differs" in proof(changed).get("says", ""),
            proof(changed))

    # Never: no run of the check.
    never = worker("n", NEVER)
    j.require("the third worker commits", j.wait(lambda: commits("n"), 120, 1), commits("n"))
    j.require("and finishes its turn", j.wait(never.resting, 90, 1))
    j.require("it never ran the check", not ran(never), never.tool_calls("Bash"))
    j.check("volee says: never tested", says(never, "never tested"), proof(never))
    listed = j.volee("ls").stdout
    j.check("volee ls has the three words",
            all(word in listed for word in ("tested on this result", "changed since the test",
                                            "never tested")), listed)
    j.say("volee ls:\n" + listed)
    j.check("the first is still said tested: the others changed nothing of it",
            proof(tested).get("key") == "tested", proof(tested))
    C.show(ui, "To review")
    j.check("To review counts the three finished works", ui.sees("3 to review", timeout=30),
            ui.screen())
    ui.show("To review, three finished works")

    # The line of each work says its size and its proof; narrower, the words get shorter and
    # the proof stays. At 80 columns the list is one line: the work on screen says both whole.
    def lines():
        found = [re.search(r"(\+\d+ −\d+[^│║]*)│", line) for line in ui.screen().split("\n")]
        return [f.group(1).strip() for f in found if f and "commit" not in f.group(1)]

    def kinds():
        def kind(line):
            if "never tested" in line or "untested" in line:
                return "never"
            return "changed" if "changed" in line else "tested" if "tested" in line else "none"
        return sorted(kind(line) for line in lines())

    for cols, rows in ((200, 56), (100, 30)):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        j.check("{}x{}: each of the three lines says its size and its own proof".format(cols, rows),
                j.wait(lambda: kinds() == ["changed", "never", "tested"], 15),
                "\n".join(lines()) + "\n" + ui.screen())
        ui.show("To review at {}x{}: size and proof on each line".format(cols, rows))
    j.tmux("resize-window", "-t", ui.window, "-x", "80", "-y", "24")
    # Its sign first: ✓ tested, ≠ changed, ✗ failed, ○ otherwise.
    whole = (r"\+\d+ −\d+ · 1 file · 1 commit · [✓≠✗○] "
             r"(tested on this result|changed since|never tested)")
    j.check("80x24: the work on screen says its size and its proof whole",
            j.wait(lambda: re.search(whole, ui.screen()), 15), ui.screen())
    ui.show("To review at 80x24")
    j.tmux("resize-window", "-t", ui.window, "-x", "200", "-y", "56")
    time.sleep(1)
    C.back(ui)
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("proof", run, sandbox="alpha", description=__doc__)
