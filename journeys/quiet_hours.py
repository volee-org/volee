"""The end of the quiet hours, once and for all that waits (ADR 0065).

`sound.quiet_hours` holds now and ends about three minutes later. Meanwhile two haikus come to
wait, one in a sentence, one with a question: volee lists both, and tells nobody. At the end,
one sound and one notification, which names both; then nothing more, neither a minute later
(`remind_after = 1`) nor when the daemon starts again.

No interface is open: the notification only shows then. Nothing comes out of the machine: a
fake player, and a fake `osascript` and `notify-send` found first on the daemon's PATH, write
what they are given to a file. The run stops before the daemon starts if a real one would
answer. The clock is the machine's: the sleep of the computer and the change to
daylight saving time are not tried here, only in the tests of `volee-daemon`.

    python3 journeys/quiet_hours.py
"""
import json
import os
import shutil
import time

import journey as J
from sound import DIALOG, PLAYERS, lines
from waits_in_text import ASK, SAY, says_it, wait_of

NOTIFIERS = ("osascript", "notify-send")
# Long enough for both agents to come to wait: the end is on a whole minute.
AT_LEAST = 180


def shown(path):
    """The notifications, each {"at": seconds, "words": [every argument]}."""
    return [json.loads(line) for line in J.read_text(path).splitlines() if line.strip()] \
        if os.path.exists(path) else []


def run(j):
    played = os.path.join(j.workdir, "played.log")
    told = os.path.join(j.workdir, "told.log")
    real = os.path.join(j.workdir, "real-player.log")
    fake = os.path.join(j.workdir, "fake-player")
    J.write_text(fake, "#!/bin/sh\npython3 -c 'import sys,time; print(time.time(), *sys.argv[1:])'"
                       " \"$@\" >> '{}'\n".format(played))
    os.chmod(fake, 0o755)
    for name in PLAYERS:
        shim = os.path.join(j.workdir, "bin", name)
        J.write_text(shim, "#!/bin/sh\necho REAL {} >> '{}'\n".format(name, real))
        os.chmod(shim, 0o755)
    for name in NOTIFIERS:
        shim = os.path.join(j.workdir, "bin", name)
        J.write_text(shim, "#!/bin/sh\npython3 -c 'import json,sys,time; "
                           "print(json.dumps({{\"at\": time.time(), \"words\": sys.argv[1:]}}))'"
                           " \"$@\" >> '{}'\n".format(told))
        os.chmod(shim, 0o755)
        j.require("{} is the fake one for the daemon".format(name),
                  shutil.which(name, path=j.env["PATH"]) == shim)

    end = (int(time.time()) + AT_LEAST + 59) // 60 * 60
    clock = lambda at: time.strftime("%H:%M", time.localtime(at))
    hours = clock(end - 3600) + "-" + clock(end)
    j.say("the quiet hours: " + hours)
    j.config("  notifications = {{ enabled = true }},\n"
             "  sound = {{ player = \"{}\", remind_after = 1, quiet_hours = \"{}\" }},\n"
             "  agents = {{ poll_interval = 2 }},\n".format(fake, hours))
    j.require("the journey's daemon starts", j.start_daemon())

    # ---- 1. in the quiet hours -------------------------------------------------------------------
    words = j.agent("words", SAY)
    asks = j.agent("asks", ASK)
    j.require("one agent wrote the sentence and rests", says_it(j, words, 1),
              words.pane.screen()[-400:])
    j.require("volee says that it waits", j.wait(lambda: wait_of(j, words), 30, 1))
    j.require("the other one asks its question", asks.pane.sees("Which tree?", DIALOG, timeout=60),
              asks.pane.screen()[-400:])
    j.require("volee heard the question",
              j.wait(lambda: any(e.get("event") == "PermissionRequest"
                                 for e in j.events(asks.session_id)), 15, 1))
    # The models were too slow, not volee: run it again.
    j.require("the quiet hours still last, and long enough to be heard", end - time.time() > 10,
              "{:.0f} s left".format(end - time.time()))
    j.wait(lambda: time.time() >= end - 2, AT_LEAST + 60, 0.5)
    j.check("no sound in the quiet hours", not lines(played), lines(played))
    j.check("and no notification", not shown(told), shown(told))

    # ---- 2. their end ------------------------------------------------------------------------------
    j.check("a sound at their end", j.wait(lambda: lines(played), 30, 0.3))
    j.check("and a notification", j.wait(lambda: shown(told), 10, 0.3))
    times = [float(line[0]) for line in lines(played)] + [one["at"] for one in shown(told)]
    j.check("not before it", times and min(times) >= end - 0.5,
            ["{:+.1f} s".format(at - end) for at in times])
    said = " ".join(shown(told)[0]["words"]) if shown(told) else ""
    j.check("the notification counts both", "2 things wait for you" in said, said)
    j.check("and names both", words.name in said and asks.name in said, said)

    # ---- 3. once -------------------------------------------------------------------------------------
    time.sleep(80)
    j.check("both still wait",
            wait_of(j, words) and asks.pane.sees("Which tree?", DIALOG, timeout=5))
    j.check("one sound, with no reminder after it", len(lines(played)) == 1, lines(played))
    j.check("and one notification", len(shown(told)) == 1, shown(told))
    j.stop_daemon()
    j.require("the daemon starts again", j.start_daemon())
    j.require("and still says that the agent waits", j.wait(lambda: wait_of(j, words), 30, 1))
    time.sleep(15)
    j.check("it does not tell the same end again", len(lines(played)) == 1 and len(shown(told)) == 1,
            (lines(played), shown(told)))
    j.check("no real sound was played", not os.path.exists(real))


if __name__ == "__main__":
    J.main("quiet-hours", run, sandbox="alpha", description=__doc__)
