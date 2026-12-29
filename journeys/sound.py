"""Sound: a real agent asks a question and volee plays one sound, once, whether or not an
interface is open; answering in the agent's own terminal makes no second one.

No sound ever comes out of the machine: the journey's `config.lua` names a fake player
(`sound.player`) that only writes what it was asked to play, and the four system players
are shadowed, in the journey's `PATH`, by shims that would write `REAL`. The journey checks
that none ran.

A haiku session is asked to use AskUserQuestion, twice. The first is asked with no volee
interface open (the daemon hears it alone), and answered in the agent's terminal. The second
is asked with the interface open. The interface's sound window (`space u n`) is then opened:
it shows the volume and marks it as `config.lua`'s, `p` plays through the same fake player,
and a change kept with `↵` is written to `sound.json` and read by `volee sound`.

    python3 journeys/sound.py
"""
import os
import time

import common as C
import journey as J

ASK = ("Use the AskUserQuestion tool exactly once, with one question \"{q}\" "
       "(header \"Pick\"), single choice, and exactly these two options: {a}, {b}. "
       "Do nothing else, whatever the answer.")
DIALOG = "enter to select"
PLAYERS = ("afplay", "paplay", "pw-play", "canberra-gtk-play")


def lines(path):
    try:
        with open(path, encoding="utf-8") as file:
            return [line.split() for line in file.read().splitlines() if line.strip()]
    except OSError:
        return []


def run(j):
    played = os.path.join(j.workdir, "played.log")
    real = os.path.join(j.workdir, "real-player.log")
    fake = os.path.join(j.workdir, "fake-player")
    J.write_text(fake, "#!/bin/sh\npython3 -c 'import sys,time; print(time.time(), *sys.argv[1:])'"
                       " \"$@\" >> '{}'\n".format(played))
    os.chmod(fake, 0o755)
    for name in PLAYERS:
        shim = os.path.join(j.workdir, "bin", name)
        J.write_text(shim, "#!/bin/sh\necho REAL {} >> '{}'\n".format(name, real))
        os.chmod(shim, 0o755)
    j.config("  sound = {{ player = \"{}\", volume = 40 }},\n".format(fake))

    j.require("the journey's daemon starts", j.start_daemon())
    status = j.volee("sound", "status").stdout
    j.check("volee sound says it plays through the fake player, at 40",
            fake in status and "volume 40" in status, status)
    j.check("and the question is on by default, the permission and finished work off",
            "for a question: \"" in status and "permission: off" in status
            and "finished: off" in status, status)

    # 1. No interface open: the daemon alone hears the question.
    agent = j.agent("ask", ASK.format(q="Which fruit?", a="Apple", b="Banana"))
    seen = time.time()
    j.require("the agent's terminal shows its question dialog",
              agent.pane.sees("Which fruit?", DIALOG, timeout=90))
    shown = time.time()
    j.require("one sound is played", j.wait(lambda: len(lines(played)) >= 1, 15, 0.2))
    first = lines(played)
    j.say("the sound was logged {:.1f} s after the dialog was seen".format(
        float(first[0][0]) - shown))
    j.check("with the interface closed, the daemon played exactly one, at volume 40",
            len(first) == 1 and first[0][-1] == "40", str(first))
    j.check("a file that exists", os.path.isfile(first[0][1]), str(first))
    time.sleep(6)
    j.check("and it does not ring again while the question waits (snapshots keep coming)",
            len(lines(played)) == 1, str(lines(played)))

    # Answered where the agent is: no second sound.
    agent.pane.keys("Down", "Enter")
    call = lambda: next((c for c in agent.tool_calls("AskUserQuestion")
                         if "Which fruit?" in str(c["input"])), None)
    got = j.wait(lambda: (call() or {}).get("result") is not None and call(), 40)
    j.check("the agent got the answer given in its terminal, Banana",
            got and "Banana" in got["result"], got and got["result"][:160])
    j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))
    time.sleep(6)
    j.check("answering in the terminal made no second sound", len(lines(played)) == 1,
            str(lines(played)))

    # 2. With the interface open, the daemon still plays: it cannot know that you look.
    ui = j.interface()
    j.require("the interface shows the session", ui.sees(j.prefix + "-ask", timeout=30))
    agent.pane.type(ASK.format(q="Which colour?", a="Red", b="Blue"), pause=1)
    agent.pane.keys("Enter")
    j.require("a question shows in Messages", C.request(ui, "Which colour?", "1 Red", "2 Blue"),
              ui.screen())
    j.check("a second sound is played, with the interface open",
            j.wait(lambda: len(lines(played)) == 2, 15, 0.2), str(lines(played)))
    time.sleep(6)
    j.check("and still only one for that question", len(lines(played)) == 2, str(lines(played)))
    # Answered in volee this time.
    j.require("the question is answered in volee", C.answer(ui, "1") and C.nobody_waits(ui),
              ui.screen())
    C.back(ui)
    time.sleep(6)
    j.check("answering in volee made no sound either", len(lines(played)) == 2,
            str(lines(played)))

    # 3. The sound window.
    ui.keys("Space", "u", "n")
    j.require("the sound window opens under space u n", ui.sees("sound", "volume", "40%"))
    ui.show("the sound window")
    j.check("it marks the volume as config.lua's",
            "(config.lua)" in ui.screen(), ui.screen()[-800:])
    ui.keys("p")
    j.check("p plays the question's sound through the same player, at 40",
            j.wait(lambda: len(lines(played)) == 3, 10, 0.2) and lines(played)[2][-1] == "40",
            str(lines(played)))
    ui.keys("Down")
    ui.keys("Right")
    j.check("a key that config.lua sets changes all the same",
            ui.sees("45%", timeout=5) and "(config.lua)" not in ui.screen(), ui.screen()[-500:])
    ui.keys("Left")
    ui.keys("Down", "Down", "Space")
    j.check("a line it does not set switches on (permission)",
            ui.sees("permission  on", timeout=5), ui.screen()[-800:])
    ui.keys("Enter")
    chosen = J.read_text(os.path.join(j.config_dir, "sound.json"))
    j.check("↵ keeps it in sound.json", '"permission"' in chosen and '"enabled": true' in chosen,
            chosen)
    status = j.volee("sound", "status").stdout
    j.check("and volee sound reads it back", "permission: \"" in status, status)
    j.volee("sound", "set", "permission.name", "Hero")
    j.volee("sound", "test", "permission")
    j.check("volee sound test plays through the fake player too",
            j.wait(lambda: len(lines(played)) == 4, 10, 0.2), str(lines(played)))
    done = j.volee("sound", "set", "volume", "20")
    j.check("volee sound set changes a key config.lua sets", done.returncode == 0
            and "20" in j.volee("sound", "status").stdout, done.stderr)

    j.check("q quits", C.quits(ui))
    j.check("no real player ran, ever", not os.path.exists(real), J.read_text(real))


if __name__ == "__main__":
    J.main("sound", run, sandbox="alpha", description=__doc__)
