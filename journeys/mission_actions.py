"""A mission and its actions: a question, its answer, what comes next, on the keyboard alone.

A repository of the run's own. `space a w` launches a mission that one agent does (haiku), from
what is asked: it answers a question, writes nothing and proposes a next step with `volee done`.
The mission is one line, `result finished`, with no branch. `o` shows the whole answer and the
step on a digit; the digit starts it in the same session. The agent writes and commits: the
branch is shown. The zoom lists both actions, `a` asks one more, which it gets and does, and the mission closes through
its window, which keeps the commit. Proved by git, the transcript and `volee mission show`.

    python3 journeys/mission_actions.py
"""
import os
import re
import time

import common as C
import journey as J
import nomux as N
from common import launch, listed, new_worker

SIZES = ((80, 24), (100, 30), (190, 50))


def run(j):
    shop = j.scratch_repository("shop")
    J.write_claude_json(j.claude_config, [j.workdir, shop])
    J.write_text(os.path.join(shop, "cart.txt"), "apples\npears\nplums\n")

    def git(*args):
        return j.run(["git", "-C", shop, *args], env=j.env).stdout.strip()
    git("add", "-A")
    git("commit", "-qm", "feat: a cart")
    j.volee("repos", "add", shop)
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface(cwd=shop)
    j.require("the Tree is up", C.up(ui))
    name = j.prefix + "-cart"

    def sizes(title, *needles, wide=()):
        """`wide`: what 80 columns have no room for."""
        for cols, rows in SIZES:
            j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
            time.sleep(0.8)
            j.check("{}, at {}x{}".format(title, cols, rows), ui.sees(
                *needles, *(wide if cols >= 100 else ()), timeout=4),
                    ui.screen())
            ui.show("{}, {}x{}".format(title, cols, rows))

    def shown():
        return j.volee("mission", "show", name).stdout

    # ---- a question -----------------------------------------------------------------------
    new_worker(j, ui, shop, name,
               "How many lines does cart.txt have? Read it and answer. Propose one next "
               "step: Add the line cherries to cart.txt")
    ui.show("the launch window")
    session = launch(j, ui, name)
    j.require("volee lists its agent", j.wait(lambda: name in listed(j), 60), ui.screen())
    C.to_tree(ui)
    j.require("the result is there to read", ui.sees("✓ 1 to review", timeout=180), shown())
    print(shown())
    screen = ui.screen()
    j.check("no branch is shown: it wrote nothing", "mission/" + name not in screen, screen)
    sizes("the mission is one line", name, "✓ 1 to review")

    # ---- what came of it, and what comes next -----------------------------------------------
    j.require("the mission is selected", C.find(ui, name), ui.screen())
    ui.keys("o")
    j.require("o opens the whole result", ui.sees("Nothing was changed.", "NEXT"), ui.screen())
    sizes("the end of the action", "Nothing was changed.")
    j.require("the step it proposed is on a digit, for a stronger agent: it writes",
              ui.sees("1  ", "new agent · opus"), ui.screen())
    ui.keys("e")
    for turned, key in (("‹ haiku ›", "Tab"), ("‹ low ›", "Enter")):
        for _ in range(8):
            if ui.sees(turned, timeout=1):
                break
            ui.keys("Right")
        ui.keys(key)
    j.require("e gives it to the agent that knows the file", ui.sees("same agent · haiku low"),
              ui.screen())
    ui.keys("1")
    j.require("a digit only chooses it", ui.sees("↵ start 1"), ui.screen())
    ui.keys("Enter")
    j.require("Enter starts it", j.wait(lambda: "cherries" in git(
        "show", "mission/" + name + ":cart.txt") or "cherries" in (J.read_text(os.path.join(
            shop, ".claude", "worktrees", name, "cart.txt")) or ""), 180), shown())
    agent = J.Agent(j, name, session["sessionId"], None)
    prompts = agent.prompts()
    j.check("in the same session", any("cherries" in p for p in prompts[1:]), prompts)
    j.check("and no other agent was started",
            len([a for a in listed(j) if a and a.startswith(j.prefix)]) == 1, list(listed(j)))

    # ---- the zoom ---------------------------------------------------------------------------
    j.require("its second result comes", j.wait(
        lambda: len(re.findall(r"✓|done", shown())) >= 2, 180), shown())
    ui.keys("Escape")
    C.to_tree(ui)
    ui.keys("+")
    # How long its answers are decides what fits on the smallest: the newest is there.
    sizes("the zoom lists its actions", "✓ 2  Add the line")
    j.check("with the first one above it", ui.sees("✓ 1  How many lines"), ui.screen())
    j.check("its branch is shown now", ui.sees("mission/" + name), ui.screen())
    ui.keys("a")
    j.require("a asks for one more", ui.sees("one more action for"), ui.screen())
    more = "Say in one word whether cart.txt has a line cherries"
    ui.type(more)
    ui.show("one more action")
    ui.keys("Enter")
    j.require("it is in the list", ui.sees("Say in one word"), ui.screen())
    print(shown())
    ui.show("three actions")
    ui.keys("Escape", "Enter")
    ui.show("its own screen")
    ui.keys("C-q")

    # ---- its own screen -----------------------------------------------------------------------
    ui.keys("Escape", "Enter")
    sizes("the view says whose screen it is", name + "  ·  mission",
          wide=[name + "  ·  mission  ·  repo shop"])
    j.check("with its branch, now that it wrote", ui.sees("·  branch mission/" + name),
            ui.screen())
    ui.keys("C-q")

    # ---- the action asked with `a`, to its end ----------------------------------------------------
    j.require("its agent has the action asked with a (its transcript)", j.wait(
        lambda: any(more in p for p in agent.prompts()), 90, 1), agent.prompts()[-2:])
    ended = j.wait(lambda: re.search(r"(?m)^ *(\d+) +done +" + re.escape(more), shown()), 180, 1)
    j.require("volee has it done", ended, shown())
    said = [c for c in agent.tool_calls("Bash") if " done " in str(c["input"].get("command"))
            and "{}/{}".format(name, ended[1]) in str(c["input"].get("command"))]
    j.check("the agent itself said so, with what came of it",
            said and said[-1]["result"] is not None and not said[-1]["error"], said or agent.tool_calls("Bash")[-2:])
    C.back(ui)
    C.to_tree(ui)
    ui.keys("+")
    j.check("the zoom has it done, over what came of it", ui.sees(
        "✓ {}  {}".format(ended[1], more), timeout=15), ui.screen())
    ui.show("the action asked with a, done")
    ui.keys("Escape")

    # ---- the closing window -------------------------------------------------------------------
    j.require("its agent rests again", j.wait(
        lambda: (N.resting(j, name, 5) and "doing" not in shown()), 180, 2), shown())
    ui.keys("Space", "a", "c")
    j.require("the closing window opens", ui.sees("close mission", timeout=20), ui.screen())

    def window():
        return "\n".join(line for line in ui.screen().splitlines() if "║" in line)
    j.require("closing says first what it does", j.wait(lambda: "↵ close" in window(), 60),
              ui.screen())
    j.check("and that its commit is not in main yet", "commit" in window(), ui.screen())
    ui.show("the closing window")
    ui.keys("Escape")


if __name__ == "__main__":
    J.main("mission-actions", run, description=__doc__)
