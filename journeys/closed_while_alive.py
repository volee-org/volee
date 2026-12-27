"""No mission is said to be closed while an agent of it runs that the close does not stop (ADR 0061).

First its agent comes while the person closes it: the project of the mission is prepared, and
`volee mission close` is typed again and again until it goes through. Then the agent of a mission
ended, the person closes it, and the same agent is started again (`claude --bg --resume`) at that
moment, 0 to 3 s after: by the command, in the window of one mission (`space a c`), then in the
window that closes what is over (`space a z`), where one more mission, left alone, is closed. The
rule is one: what is said to be closed never runs, and what runs keeps its folder and its mission.
Proved by Claude Code's own list and the disk. Agents are haiku.

    python3 journeys/closed_while_alive.py
"""
import os
import threading
import time

import journey as J
from common import REST, listed, say_done, state

LASTS = 8


def run(j):
    slow, quick = j.scratch_repository("slow"), j.scratch_repository("quick")
    J.write_claude_json(j.claude_config, [j.workdir, slow, quick])
    for repo in (slow, quick):
        j.volee("repos", "add", repo)
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface(cwd=quick, cols=190, rows=50)
    j.require("the Tree is up", ui.sees("1 Tree"))

    def agents(name):
        """The live sessions called `name`, as Claude Code lists them."""
        found = [s for s in j.claude_sessions(unfiltered=True)
                 if s.get("pid") and s.get("name") == name]
        for session in found:
            if session["sessionId"] not in j.ids:
                j.ids.append(session["sessionId"])
                j._write_allowed()
        return found

    def launch(repo, name):
        done = j.volee("launch", "worker", repo, name, "Reply with the single word ready.",
                       "--model", "haiku", "--effort", "low")
        j.require(name + " is launched", done.returncode == 0, done.stdout + done.stderr)

    def is_open(name):
        return name in j.volee("mission", "ls").stdout

    def close(name):
        return j.volee("mission", "close", name, "--undone", "1")

    def holds(name, folder, said):
        """The rule, looked at for as long as an agent takes to come."""
        until, wrong = time.monotonic() + 20, None
        while time.monotonic() < until and not wrong:
            runs, there = agents(name), is_open(name)
            if runs and not there:
                wrong = "it runs, and its mission is closed"
            elif runs and folder and not os.path.isdir(folder):
                wrong = "it runs in a folder that is gone"
            time.sleep(1)
        j.check("{}: what is closed does not run, what runs keeps its folder".format(name),
                not wrong, (wrong, said))
        j.say("{} is {}, its agent {}".format(name, "open" if is_open(name) else "closed",
                                              "runs" if agents(name) else "does not run"))

    # ---- its agent comes while it is closed ----------------------------------------------------
    lasts = ["prepare", "agree", slow, "--run", "sleep {}".format(LASTS)]
    code = j.volee(*lasts).stdout.rsplit("--shown ", 1)[-1].split()[0]
    j.require("the person agrees to a preparation that lasts",
              j.volee(*lasts, "--shown", code).returncode == 0)
    for n in range(3):
        name = "{}-come{}".format(j.prefix, n)
        launch(slow, name)
        tries, until = 0, time.monotonic() + 180
        done = close(name)
        while done.returncode != 0 and time.monotonic() < until:
            tries += 1
            time.sleep(0.2 * n)
            done = close(name)
        said = done.stdout + done.stderr
        j.check("{} is closed in the end, after {} refusals".format(name, tries),
                done.returncode == 0 and tries > 0, said)
        holds(name, None, said)

    # ---- its agent is started again while it is closed ------------------------------------------
    def ended(name):
        """A mission whose agent answered, was said to be done, and ended. (session, folder)."""
        launch(quick, name)
        j.require(name + " rests", j.wait(
            lambda: agents(name) and state(listed(j).get(name)) in REST, 180, 1), listed(j).get(name))
        say_done(j, name)
        row, session = listed(j)[name], agents(name)[0]
        j.run([j.claude_program, "stop", session["sessionId"][:8]])
        j.require(name + " ended", j.wait(lambda: not agents(name), 60, 1), agents(name))
        j.require("and volee knows", j.wait(
            lambda: not listed(j).get(name, {}).get("alive", True), 60, 1), listed(j).get(name))
        return row["session_id"], row["cwd"]

    def again(session, folder, delay):
        """The same agent, taken up again outside volee, `delay` seconds from now."""
        def later():
            time.sleep(delay)
            if os.path.isdir(folder):
                done = j.run([j.claude_program, "--bg", "--resume", session, "Say hello."],
                             cwd=folder)
                j.say("resumed after {} s: {}".format(delay, (done.stdout + done.stderr)[:120]))
            else:
                j.say("after {} s its folder is gone: nothing to resume".format(delay))
        thread = threading.Thread(target=later)
        thread.start()
        return thread

    for delay in (0, 0.5, 1, 2):
        name = "{}-back{}".format(j.prefix, str(delay).replace(".", ""))
        session, folder = ended(name)
        thread = again(session, folder, delay)
        done = close(name)
        thread.join()
        holds(name, folder, done.stdout + done.stderr)

    def select(name):
        ui.keys("Escape", "2", "/")
        ui.keys(*(["BSpace"] * 40))
        ui.type(name)
        ui.keys("Enter")
        return ui.sees("mission · " + name, timeout=30)

    for delay in (0, 1):
        name = "{}-win{}".format(j.prefix, delay)
        session, folder = ended(name)
        j.require("the person selects it", select(name), ui.screen())
        ui.keys("Space", "a", "c")
        j.require("the window says what closing does",
                  ui.sees("The mission is marked closed", timeout=30), ui.screen())
        time.sleep(1.2)
        thread = again(session, folder, delay)
        ui.keys("Enter")
        thread.join()
        holds(name, folder, ui.screen())
        ui.keys("Escape", "Escape")

    # ---- several at once --------------------------------------------------------------------------
    names = ["{}-all{}".format(j.prefix, n) for n in range(4)]
    were = {name: ended(name) for name in names}
    for name in names:
        # What came of it is read, or the mission is not over.
        j.require("the person selects " + name, select(name), ui.screen())
        ui.keys("o")
        time.sleep(1)
        ui.keys("Escape")
    ui.keys("Escape", "1")
    j.require("one of them is selected", select(names[0]), ui.screen())
    ui.keys("Space", "a", "z")
    j.require("the window closes all of them", ui.sees("CLOSES · ", "y close", timeout=60), ui.screen())
    ui.show("what is over")
    time.sleep(1.2)
    threads = [again(*were[name], delay) for name, delay in zip(names, (1, 2, 3))]
    ui.keys("y")
    for thread in threads:
        thread.join()
    j.check("the one left alone is closed", j.wait(lambda: not is_open(names[3]), 90, 1),
            j.volee("mission", "ls").stdout)
    ui.sees("esc close", timeout=60)
    ui.show("what was closed")
    said = ui.screen()
    for name in names[:3]:
        holds(name, were[name][1], said)


if __name__ == "__main__":
    J.main("closed-while-alive", run, description=__doc__)
