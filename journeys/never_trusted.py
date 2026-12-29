"""An agent in a folder Claude Code was never allowed in: the person is asked, or told.

Claude Code asks once, for each new folder, whether the person trusts it. A session in its
background has no terminal to ask in. Every other journey runs in folders trusted before it
starts; in this one nothing is, as on a machine where somebody just installed both.

Three times the person asks volee for an agent: the AI of the guided start in a new
repository, the same one in their home folder, and the first worker of a project nobody
opened. Each time one of two things is right. Claude Code's own question is on the screen, in
a terminal, and the person answers it there: the agent then works. Or volee says why there is
no agent and what to do, and in the guided start `m` goes on without an AI. Never a screen
that waits for nothing, and never a trust that volee wrote by itself: read in the run's own
`.claude.json` before the person answers. volee runs in no multiplexer.

    python3 journeys/never_trusted.py
"""
import json
import os
import time

import common as C
import journey as J
import nomux as N

SETUP = "volee setup"
# The words of Claude Code's own question, and of its first answer.
QUESTION = "trust this folder"
YES = "Yes, I trust this folder"
# Where volee may start the AI of the guided start, whatever the folder it was typed in.
FIRST = "first-start"
OPENS = "t opens Claude Code"
WORK = "Reply with the single word ok. Use no tool."


def trusted(j):
    """The folders Claude Code keeps as trusted, in the run's own configuration."""
    text = J.read_text(os.path.join(j.claude_config, ".claude.json")) or "{}"
    return sorted(path for path, kept in json.loads(text).get("projects", {}).items()
                  if kept.get("hasTrustDialogAccepted"))


def trust_nothing(j):
    """Takes back the trust the harness gave the folders of the run."""
    path = os.path.join(j.claude_config, ".claude.json")
    data = json.loads(J.read_text(path))
    data["projects"] = {}
    J.write_text(path, json.dumps(data, indent=1))


def says_why(screen, folder):
    """Whether a screen says that the folder is not trusted, names it, and says it to the end: a
    sentence cut at the edge of its window does not say what to do. The AI of the guided start may
    work in a folder of volee's own, `FIRST`."""
    rows = [row.strip(" ┃│╭╮╰╯") for row in screen.splitlines()]
    at = next((n for n, row in enumerate(rows) if "trust" in row.lower() and QUESTION not in row), None)
    if at is None:
        return False
    # The paragraph it is in: folded on several rows when it is long.
    first = last = at
    while first and rows[first - 1]:
        first -= 1
    while last + 1 < len(rows) and rows[last + 1]:
        last += 1
    said = rows[first:last + 1]
    names = (os.path.basename(folder), FIRST)
    return not any(row.endswith("…") for row in said) and any(name in "".join(said) for name in names)


def answered(j, ui, what, name, folder):
    """What the person has once they asked for the agent `name` in `folder`: "asked", the
    question, which they answer, and the agent works; "told", why there is none; or None."""
    def there():
        screen = ui.screen()
        return "asked" if YES in screen else "told" if says_why(screen, folder) else None
    seen = j.wait(there, 60, 0.5)
    ui.show("{}: a minute after it was asked for".format(what) if not seen
            else "{}: the person is {}".format(what, seen))
    j.check(what + ": the person is asked by Claude Code, or told why there is no agent", seen,
            ui.screen()[-1500:])
    j.check(what + ": volee did not trust the folder by itself", not trusted(j), trusted(j))
    if seen != "asked":
        return seen
    if N.mode(ui) == "NORMAL":
        j.require(what + ": i gives the keyboard to the question", N.write(ui))
    time.sleep(1)
    if "❯ 1. " + YES not in ui.screen() and "❯ " + YES not in ui.screen():
        ui.keys("Up")  # Its first answer may be the one that leaves.
    j.require(what + ": the answer that trusts is chosen", j.wait(
        lambda: any("❯" in line and YES in line for line in ui.screen().splitlines()), 5), ui.screen())
    ui.keys("Enter")
    session = j.wait(lambda: N.find_session(j, name, folder), 90, 1)
    j.require(what + ": then the agent is there", session, ui.screen()[-1500:])
    N.adopt_id(j, session)
    agent = J.Agent(j, name, session["sessionId"], None)
    j.check(what + ": and it was given its words", j.wait(agent.prompts, 60, 1))
    return seen


def to_the_ai(j, ui):
    """The guided start, to the step that asks which AI looks for the projects."""
    j.require("the guided start opens", ui.sees("welcome to volee", timeout=30))
    time.sleep(2)  # Keys are ignored while the machine is looked at.
    ui.keys("Enter")
    j.require("colors", ui.sees("the colors of volee"))
    ui.keys("Enter")
    j.require("choices", ui.sees("your choices"))
    ui.keys("Enter")
    if ui.sees("Write", "changes?", timeout=5) or ui.sees("Write 1 change?", timeout=1):
        ui.keys("y")
    j.require("the AI step", ui.card("choose your AI", "Claude Code", timeout=30))
    j.config()  # Its own port and its silence again: the guided start wrote another one.


def opens_it(j, ui, what, yes):
    """`t`, where volee offers it: Claude Code's own question in a terminal, answered yes or no.
    volee starts the session after a yes, once that terminal is left, and says why again after a no."""
    ui.keys("t")
    j.require(what + ": t shows Claude Code's question", ui.sees(YES, timeout=60), ui.screen())
    ui.show(what + ": the question")
    j.check(what + ": nothing is trusted before the answer", not trusted(j), trusted(j))
    if N.mode(ui) == "NORMAL":
        j.require(what + ": i gives the keyboard to the question", N.write(ui))
    time.sleep(1)
    wanted = YES if yes else "No, exit"
    for _ in range(3):
        if any("❯" in line and wanted in line for line in ui.screen().splitlines()):
            break
        ui.keys("Up" if yes else "Down")
        time.sleep(0.5)
    j.require(what + ": the answer is chosen: " + wanted, any(
        "❯" in line and wanted in line for line in ui.screen().splitlines()), ui.screen())
    ui.keys("Enter")
    j.require(what + ": the question is gone", ui.lacks(YES), ui.screen())
    j.check(what + ": trusted by that answer only", j.wait(lambda: bool(trusted(j)) == yes, 10, 0.5), trusted(j))
    time.sleep(1)
    if N.mode(ui):
        N.leave(ui)


def in_the_guided_start(j, what, folder, yes):
    """The AI of the guided start in `folder`, then the start goes on: with the AI after a `yes` to
    Claude Code's question, without it otherwise."""
    # As on a machine where volee was never opened: the guided start opens by itself.
    for path in (j.config_file, os.path.join(j.state_dir, "setup-seen")):
        if os.path.exists(path):
            os.remove(path)
    ui = N.interface(j, folder)
    to_the_ai(j, ui)
    ui.keys("Enter")
    seen = answered(j, ui, what, SETUP, folder)
    if seen == "asked":
        j.check(what + ": ctrl+q gives volee back", N.leave(ui, SETUP))
        return ui
    if OPENS in ui.screen():
        opens_it(j, ui, what, yes)
        if yes:
            own = os.path.join(j.state_dir, FIRST)
            session = j.wait(lambda: N.find_session(j, SETUP, own), 90, 1)
            j.check(what + ": the AI starts once its folder is trusted", session, ui.screen()[-1500:])
            if session:
                N.adopt_id(j, session)
                j.check(what + ": and volee opens it", N.opened(ui, SETUP, 30) and N.leave(ui, SETUP), ui.screen())
            return ui
        j.check(what + ": after a no, volee says why again, whole", j.wait(
            lambda: says_why(ui.screen(), folder), 60, 0.5), ui.screen())
    ui.keys("m")
    j.check(what + ": m goes on without an AI, to the projects",
            ui.sees("your projects", timeout=30), ui.screen())
    return ui


def run(j):
    real = J.digest(J.ACCOUNT_SETTINGS)
    new, unopened = (os.path.realpath(j.scratch_repository(name)) for name in ("bakery", "harbour"))
    home = os.path.realpath(j.home)
    j.roots += [new, unopened, home]
    trust_nothing(j)
    j._write_allowed()
    N.log_claude(j)
    j.require("nothing is trusted", not trusted(j), trusted(j))
    j.require("the journey's daemon starts", j.start_daemon())

    first = in_the_guided_start(j, "a new folder", new, yes=False)
    trust_nothing(j)
    second = in_the_guided_start(j, "the home folder", home, yes=True)
    j.tmux("kill-window", "-t", first.window)
    trust_nothing(j)

    # ---- the first agent of a project nobody opened -----------------------------------------------
    ui = N.interface(j, cwd=unopened)
    j.tmux("kill-window", "-t", second.window)
    j.require("volee opens on its list", C.up(ui, timeout=30))
    worker = j.prefix + "-w"
    C.new_worker(j, ui, unopened, worker, WORK)
    ui.keys("Enter")
    seen = answered(j, ui, "the first worker", worker, unopened)
    if seen != "asked":
        j.check("the first worker: volee lists none that would never come",
                worker not in C.listed(j) or not C.listed(j)[worker].get("alive"), C.listed(j).get(worker))
    j.check("the person's own ~/.claude/settings.json did not change", J.account_left_alone(real))


if __name__ == "__main__":
    J.main("never-trusted", run, description=__doc__)
