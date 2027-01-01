"""To review: finished work has a window of its own, apart from what waits in Messages.

Two real haiku workers, each in its own worktree (`claude -w`), commit a file under trials/,
and a third session asks a question. The top line then has two counts, never added: who waits,
and what is to review; the bottom line names both windows with their counts, at three sizes.
`M` has the question and no finished work, `R` has the two works and no question, and each
names the key of the other. In To review the arrows go from one work to the next, `↵` with
nothing chosen opens the review window on the change, a digit then `↵` keeps a work for later
or puts it away, and `n` goes back to who waits. `o` on a finished agent opens its work over
To review, `K` is the key of the risk there, and `R` leaves an open work for To review.
Each line of the list says the size of its change, and `m` opens the work before it asks.
Nothing is merged: main is read in git at the end.

    python3 journeys/to_review.py
"""
import re
import time

import common as C
import journey as J

TASK = ("Create the file trials/{name} containing exactly one line: first. Then run "
        "`git add trials/{name}` and `git commit -m \"feat: add {name}\"`. Do nothing else on "
        "your own initiative, whatever the result.")
ASK = ("Use the AskUserQuestion tool exactly once, with one question \"Which fruit?\" "
       "(header \"Fruit\"), single choice, and exactly these three options: Apple, "
       "Banana, Cherry. Do nothing else, whatever the answer.")
SIZES = ((200, 56), (100, 30), (80, 24))


def run(j):
    j.require("the journey's daemon starts", j.start_daemon())
    git = j.sandbox.git
    base = git("rev-parse", "main").stdout.strip()
    files = {key: "{}-{}.txt".format(j.prefix, key) for key in ("a", "b")}

    def commits(key):
        branch = "worktree-{}-{}".format(j.prefix, key)
        return git("log", "--format=%s", "main.." + branch).stdout.splitlines()

    workers = {key: j.agent(key, TASK.format(name=files[key]), mode="acceptEdits",
                            extra=["-w", j.prefix + "-" + key, "--allowedTools", "Bash"])
               for key in files}
    asker = j.agent("ask", ASK)
    ui = j.interface()
    for key, worker in workers.items():
        j.require("the worker {} commits on its own branch".format(key),
                  j.wait(lambda key=key: commits(key), 150, 1), commits(key))
        j.require("and finishes its turn", j.wait(worker.resting, 90, 1))

    def size(cols, rows):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        time.sleep(0.8)

    def top():
        return ui.screen().splitlines()[0]

    def bottom():
        return [line for line in ui.screen().splitlines() if line.strip()][-1]

    def on_line():
        """The lines of To review the cursor is on (what the work is about, then its agent
        and its size), or ''."""
        return " ".join(line for line in C.inside(ui) if "▌" in line)

    def listed():
        """The works of To review, in the order of its list: `a` and `b`."""
        found = []
        for line in C.inside(ui):
            for key, worker in workers.items():
                # Its agent is named under what the work is about, left of the three parts.
                if worker.name[:12] + " · +" in line.split("│")[0] and key not in found:
                    found.append(key)
        return found

    def pressed(key, *words):
        """Presses a key once the line was there long enough, as volee asks: whether the
        window then says these words."""
        ui.lacks("This just came", timeout=10)
        for _ in range(3):
            ui.keys(key)
            if ui.sees(*words, timeout=3):
                return True
        return False

    def here():
        """Which of the two works the cursor is on: `a`, `b` or None."""
        line = on_line()
        return next((key for key, worker in workers.items() if worker.name[:12] in line), None)

    # ---- two counts, on the top line and on the bottom line ---------------------------------
    j.require("the top line says that one waits and that two works are to review",
              j.wait(lambda: "1 waits for you" in top() and "✓ 2 to review" in top(), 120),
              ui.screen())
    for cols, rows in SIZES:
        size(cols, rows)
        j.check("both counts are on the top line at {}x{}, never added".format(cols, rows),
                j.wait(lambda: "◉ 1 waits for you" in top() and "✓ 2 to review" in top(), 10),
                top())
        j.check("the bottom line names both windows with their counts at {}x{}".format(cols, rows),
                "M Messages 1" in bottom() and "R To review 2" in bottom() and "q quit" in bottom(),
                bottom())
        ui.show("the tree at {}x{}".format(cols, rows))
    size(200, 56)

    # ---- Messages: what waits, and nothing else ---------------------------------------------
    ui.still()
    C.show(ui, "Messages")
    j.require("Messages has the question", ui.card("Which fruit?", "1 Apple", "3 Cherry"),
              ui.screen())
    inside = "\n".join(C.inside(ui))
    j.check("and no finished work", "Merge it" not in inside and "FINISHED" not in inside, inside)
    j.check("one faint line says where it went", "R 2 to review" in inside, inside)
    j.check("its frame names the key of To review", "╔═ Messages ═ R To review ═" in ui.screen(),
            ui.screen()[:600])
    ui.show("Messages")

    # ---- To review: the finished work, and nothing else -------------------------------------
    ui.keys("R")
    j.require("R opens To review from Messages", j.wait(lambda: C.window(ui) == "To review", 15),
              ui.screen())
    j.require("it has the two works, with one line of keys for what can be done with one",
              ui.card("2 to review", workers["a"].name[:12], workers["b"].name[:12],
                      "+1 −0", "↵ read the change", "m merge", "f ask for a fix"), ui.screen())
    j.check("the work under the cursor is in three parts",
            ui.sees("ASKED", "DONE", "TO KNOW", "what volee checked itself", timeout=20),
            ui.screen())
    j.check("and the five numbered choices are gone",
            "Merge it" not in ui.screen() and "Keep it for later" not in ui.screen(), ui.screen())
    inside = "\n".join(C.inside(ui))
    j.check("and no question", "Which fruit?" not in inside, inside)
    j.check("it says how many wait in Messages", "M Messages 1" in inside, inside)
    j.check("its frame names the key of Messages", "╔═ To review ═ M Messages ═" in ui.screen(),
            ui.screen()[:600])
    ui.show("To review")

    # ---- the arrows go from one work to the next --------------------------------------------
    # It opens on the work of the agent selected, which may be the second: `k` goes to the top.
    order = listed()
    j.require("the two works are listed, one line each", sorted(order) == ["a", "b"], order)
    first, other = order
    j.require("the cursor is on one of the two works", here() in workers, on_line())
    ui.keys("k")
    j.check("k goes up to the first work", j.wait(lambda: here() == first, 5), on_line())
    ui.keys("Down")
    j.check("↓ goes to the next work", j.wait(lambda: here() == other, 5), on_line())
    j.check("and what is shown beside the list is that work",
            ui.sees(workers[other].name + " · ", timeout=5), ui.screen())
    ui.keys("Down")
    time.sleep(0.6)
    j.check("the list ends there", here() == other, on_line())
    ui.keys("Up")
    j.check("↑ goes back up", j.wait(lambda: here() == first, 5), on_line())

    # ---- ↵ with nothing chosen: the change, in the review window ----------------------------
    ui.lacks("This just came", timeout=10)
    j.check("the bottom of the window says what ↵ does", ui.sees("↵ read the change"),
            ui.screen()[-600:])
    ui.keys("Enter")
    j.require("↵ opens the review window on the change of that work",
              ui.sees("Review", files[first], timeout=30), ui.screen())
    ui.show("the review window, from To review")
    time.sleep(1)
    ui.keys("Escape")
    j.require("esc comes back to the same line of To review",
              j.wait(lambda: C.window(ui) == "To review" and here() == first, 15), ui.screen())

    # ---- the line of a work says its size; m opens the work first, and merges nothing -------
    def sized():
        """The size a line of the list gives: what stands before the bar that parts the window."""
        found = [re.search(r"(\+\d+ −\d+[^│║]*)│", line) for line in ui.screen().split("\n")]
        return [f.group(1).strip() for f in found if f and "commit" not in f.group(1)]

    j.check("each line of the list says the size of its change, and no count of commits",
            j.wait(lambda: len(sized()) == 2, 10), ui.screen())
    ui.show("To review: the size of each work on its line")
    j.check("the bottom of the window names m", ui.sees("m merge"), ui.screen()[-600:])
    ui.keys("m")
    j.require("m opens the work first, and says that the next one asks",
              ui.sees("press m again", timeout=15), ui.screen())
    time.sleep(1)
    ui.keys("Escape")
    j.require("esc comes back to its line of To review, nothing asked and nothing merged",
              j.wait(lambda: C.window(ui) == "To review" and here() == first, 15), ui.screen())

    # ---- n: back to who waits ---------------------------------------------------------------
    ui.keys("n")
    j.check("n leaves the finished work for the question, in Messages",
            j.wait(lambda: C.window(ui) == "Messages", 10) and ui.sees("Which fruit?"),
            ui.screen())
    ui.keys("n")
    time.sleep(0.6)
    j.check("and never walks to finished work", C.window(ui) == "Messages"
            and "Merge it" not in "\n".join(C.inside(ui)), ui.screen())
    ui.keys("R")
    j.require("R comes back to To review", j.wait(lambda: C.window(ui) == "To review", 15),
              ui.screen())

    # ---- later, and seen --------------------------------------------------------------------
    kept = here()
    j.require("a work is under the cursor", kept in workers, on_line())
    j.check("a digit chooses nothing on a finished work, and says so",
            pressed("4", "The digits are gone here"), ui.screen()[-600:])
    j.check("and the work is still under the cursor", here() == kept, on_line())
    j.check("v shows the whole request, as it was written",
            pressed("v", "v back to the three parts") and ui.lacks("TO KNOW", timeout=5),
            ui.screen())
    ui.show("To review: the whole request")
    j.check("v again gives the three parts back", pressed("v", "TO KNOW"), ui.screen())
    ui.lacks("This just came", timeout=10)
    ui.keys("a")
    j.check("a opens the review window on the explanation of this work",
            ui.sees("Review", "explanation", timeout=30), ui.screen())
    ui.show("the review window, opened on the explanation with a")
    time.sleep(1)
    ui.keys("Escape")
    if not j.wait(lambda: C.window(ui) == "To review", 5):
        ui.keys("Escape")
    j.check("esc comes back to its line of To review",
            j.wait(lambda: C.window(ui) == "To review" and here() == kept, 15), ui.screen())
    j.check("z keeps it for later, and says where it stays",
            pressed("z", "Kept for later", "stays in To review"), ui.screen()[-600:])
    put_away = "b" if kept == "a" else "a"
    j.check("the cursor goes to the other work", j.wait(lambda: here() == put_away, 10), on_line())
    j.check("both are still counted", "✓ 2 to review" in top(), top())
    ui.lacks("This just came", timeout=10)
    ui.keys("x")
    j.check("x puts the other away: one is left to review, at the top too",
            j.wait(lambda: "✓ 1 to review" in top() and "1 to review" in "\n".join(C.inside(ui)),
                   20), ui.screen())
    j.check("and the one that is left is the one kept for later",
            j.wait(lambda: here() == kept, 10), on_line())
    ui.show("To review, one kept for later, one put away")

    # ---- o on the finished agent, K, and R from its work ------------------------------------
    j.require("the finished agent is selected", C.find(ui, workers[kept].name), ui.screen())
    ui.still()
    ui.keys("o")
    j.require("o opens its work", ui.sees("SUMMARY", "COMMITS", files[kept], timeout=30),
              ui.screen())
    j.check("the risk by hand is on K", re.search(r"\bK risk\b", ui.screen()), ui.screen()[-600:])
    ui.show("the work, opened with o")
    time.sleep(1)
    ui.keys("Escape")
    j.check("esc closes the work on its line of To review",
            j.wait(lambda: C.window(ui) == "To review" and here() == kept, 15)
            and ui.lacks("SUMMARY", timeout=3), ui.screen())
    j.require("m opens the same work from the window, and merges nothing",
              pressed("m", "press m again") and ui.sees("SUMMARY", "COMMITS"), ui.screen())
    time.sleep(1)
    ui.keys("R")
    j.check("R leaves an open work for To review",
            ui.lacks("SUMMARY", timeout=10) and C.window(ui) == "To review", ui.screen())
    ui.keys("R")
    j.check("and R again closes it", j.wait(lambda: C.window(ui) is None, 10), ui.screen())

    # ---- nothing was done to the work or to who waits ---------------------------------------
    j.check("main did not move", git("rev-parse", "main").stdout.strip() == base)
    j.check("each work is still one commit on its branch",
            all(len(commits(key)) == 1 for key in files), {key: commits(key) for key in files})
    call = next((c for c in asker.tool_calls("AskUserQuestion")
                 if "Which fruit?" in str(c["input"])), None)
    j.check("the question was not answered: it still waits",
            call is not None and call.get("result") is None and "1 waits for you" in top(), call)
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("to-review", run, sandbox="alpha", description=__doc__)
