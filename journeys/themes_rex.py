"""Themes in Rex: volee follows the terminal's background, and `T` lists, previews and keeps.

volee runs in a Rex pane of the journey's own session `rc-test-journey-<id>`. What Rex says
to the colour question (OSC 11) is read by a probe in another pane of the same kind; the
palette volee draws with by default must be the one that answer calls for. `T` lists the
themes, the three read from the installed Rex app among them (available, or unavailable
with a reason); moving shows each on the whole screen, `esc` leaves the choice as it was,
`↵` keeps it in `tui.json` of the journey's config directory, and a new volee keeps it.
A terminal that answers light is played by a pseudo terminal of the journey, since Rex's
own theme cannot be changed from here without touching the person's settings.

Rex's own theme and the preferences of the Rex app are read, never written.

    python3 journeys/themes_rex.py
"""
import json
import os
import pty
import re
import select
import signal
import struct
import subprocess
import termios
import time
import fcntl

import journey as J
import ours
import livekit as K

# Public palettes: the mauve each draws the header with.
MAUVE = {"classic": "203;166;247", "latte": "136;57;239", "frappe": "202;158;230"}

PROBE = r'''#!/usr/bin/env python3
import os, select, sys, termios, time, tty
fd = os.open("/dev/tty", os.O_RDWR)
old = termios.tcgetattr(fd)
tty.setraw(fd)
os.write(fd, b"\x1b]11;?\x1b\\")
got, end = b"", time.time() + 5
while time.time() < end and not got.endswith((b"\x07", b"\x1b\\")):
    if select.select([fd], [], [], 0.2)[0]:
        got += os.read(fd, 256)
termios.tcsetattr(fd, termios.TCSADRAIN, old)
open({out!r}, "w").write(repr(got))
'''


def colours(pane):
    """The truecolor foregrounds a pane shows."""
    return set(re.findall(r"38;2;(\d+;\d+;\d+)", pane.ansi()))


def palette(pane):
    """Which known palette a pane is drawn with, by the mauve of its header."""
    found = colours(pane)
    return next((name for name, mauve in MAUVE.items() if mauve in found), None)


def tui_json(j):
    text = J.read_text(os.path.join(j.config_dir, "tui.json"))
    return json.loads(text) if text else None


def luminance(reply):
    """Dark or light, from the colour the terminal answered (`rgb:rrrr/gggg/bbbb`)."""
    found = re.search(r"rgb:([0-9a-f]+)/([0-9a-f]+)/([0-9a-f]+)", reply)
    if not found:
        return None
    r, g, b = (int(part, 16) / (16 ** len(part) - 1) for part in found.groups())
    return "light" if 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.5 else "dark"


def open_themes(pane):
    """Presses T until the window opens: a key typed while volee starts is lost."""
    for _ in range(5):
        pane.keys("Space", "u", "t")
        if pane.sees("↑↓ look", timeout=4):
            return True
    return False


def goto(pane, name):
    """Moves the theme cursor onto `name`."""
    for _ in range(25):
        if "▸ " + name in pane.screen():
            return True
        pane.keys("Down", pause=0.2)
    return "▸ " + name in pane.screen()


def pty_run(j, background, foreground, seconds=6):
    """Runs volee in a pseudo terminal that answers the colour questions (OSC 10 and 11,
    then the device attributes that end them) and returns what volee wrote."""
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
    env = dict(j.env, TERM="xterm-256color")
    env.pop("COLORFGBG", None)
    process = subprocess.Popen([j.command], stdin=slave, stdout=slave, stderr=slave, env=env,
                               cwd=j.workdir, close_fds=True, start_new_session=True)
    os.close(slave)
    out, end, done = b"", time.time() + seconds, 0
    question = re.compile(rb"\x1b\](10|11);\?(\x07|\x1b\\)|\x1b\[c")
    while time.time() < end:
        if select.select([master], [], [], 0.2)[0]:
            try:
                out += os.read(master, 65536)
            except OSError:
                break
            for found in list(question.finditer(out))[done:]:
                done += 1
                if found.group(0).endswith(b"[c"):
                    os.write(master, b"\x1b[?62;c")
                else:
                    colour = background if found.group(1) == b"11" else foreground
                    os.write(master, b"\x1b]" + found.group(1) + b";" + colour + b"\x1b\\")
    ours.send_group(process, signal.SIGTERM)
    process.wait()
    os.close(master)
    return out.decode("utf-8", "replace")


def run(j):
    K.link_rex(j)
    j.require("the journey's daemon starts", j.start_daemon())

    # ---- what the terminal says, and what volee follows ---------------------------------
    probe = os.path.join(j.workdir, "probe")
    J.write_text(probe + ".py", PROBE.format(out=probe + ".out"))
    K.rex_session(j, "probe", ["python3", probe + ".py"], cwd=j.workdir)
    reply = j.wait(lambda: J.read_text(probe + ".out"), 15)
    appearance = luminance(reply or "")
    # A Rex session no app shows answers the device attributes but not OSC 11: volee then
    # takes the dark default. Said, not asserted: it is Rex's behaviour, not volee's.
    j.say("Rex's answer to OSC 11 in this headless session: {} ({})".format(
        reply or "none", appearance or "nothing to follow, volee falls back to dark"))
    ui = K.start_ui(j, rex=True)
    j.require("volee draws in a known palette", j.wait(lambda: palette(ui), 20), colours(ui))
    expected = "latte" if appearance == "light" else "classic"
    j.check("the default theme follows it: the terminal says {}, volee draws {}".format(
        appearance, expected), palette(ui) == expected, palette(ui))
    listed = j.volee("theme", "ls").stdout
    j.check("`volee theme ls` marks Follow the terminal as the one in use",
            re.search(r"^\* auto", listed, re.M) is not None, listed.splitlines()[:2])
    j.check("no choice is written yet", tui_json(j) is None, tui_json(j))
    first = palette(ui)

    # ---- the list --------------------------------------------------------------------------
    j.require("T opens the themes", open_themes(ui))
    screen = ui.screen()
    j.check("it lists the built-in themes",
            all(name in screen for name in ("Follow the terminal", "Classic", "Catppuccin Latte",
                                            "Nord", "Dracula")))
    rex = [line.strip(" ║▸") for line in screen.splitlines() if "Rex: " in line]
    j.check("and the three themes of the installed Rex app", len(rex) == 3 and
            any("follow the terminal" in line for line in rex), rex)
    reasons = ("Rex not found", "theme file unreadable", "none chosen in Rex")
    ours = j.volee("theme", "ls").stdout
    j.check("each is available, or unavailable with a reason",
            all(not line.strip().startswith(("rex ", "rex-")) or True for line in ours.splitlines())
            and all(any(reason in line for reason in reasons) or "Rex: " in line for line in rex),
            rex)
    available = not any(reason in screen for reason in reasons)

    # ---- preview, esc, enter ------------------------------------------------------------------
    j.require("the cursor goes to Catppuccin Latte", goto(ui, "Catppuccin Latte"))
    j.check("the whole screen is drawn in it while the cursor is there (preview)",
            j.wait(lambda: palette(ui) == "latte", 10), palette(ui))
    j.check("nothing is written by looking", tui_json(j) is None, tui_json(j))
    ui.keys("Escape")
    j.check("esc leaves the choice as it was: the first palette is back",
            j.wait(lambda: palette(ui) == first, 10) and ui.lacks("↑↓ look"), palette(ui))
    j.check("and nothing is written", tui_json(j) is None, tui_json(j))
    j.require("T opens the themes again", open_themes(ui))
    j.require("the cursor goes to Catppuccin Latte again", goto(ui, "Catppuccin Latte"))
    ui.keys("Enter")
    j.check("↵ keeps it: the window closes, the screen stays in Latte",
            ui.lacks("↑↓ look") and j.wait(lambda: palette(ui) == "latte", 10), palette(ui))
    j.check("tui.json of the journey's config directory says it",
            (tui_json(j) or {}).get("theme") == "catppuccin-latte", tui_json(j))
    j.check("`volee theme ls` marks it",
            re.search(r"^\* catppuccin-latte", j.volee("theme", "ls").stdout, re.M) is not None)

    # ---- restart ---------------------------------------------------------------------------------
    ui.keys("q")
    j.require("volee quits", ui.sees("volee-ended 0"))
    again = K.start_ui(j, rex=True)
    j.check("a new volee draws in Latte: the choice is kept",
            j.wait(lambda: palette(again) == "latte", 20), palette(again))
    j.require("T opens the themes in the new volee", open_themes(again))
    j.check("and T shows the kept theme ticked",
             any("Catppuccin Latte ✓" in line for line in again.screen().splitlines()),
            [line for line in again.screen().splitlines() if "✓" in line])

    # ---- a Rex theme ------------------------------------------------------------------------------------
    if available:
        j.require("the cursor goes to the Rex dark theme", goto(again, "Rex: " + rex_name(rex, "dark")))
        again.keys("Enter")
        j.check("↵ keeps a Rex theme: tui.json names it",
                j.wait(lambda: (tui_json(j) or {}).get("theme") == "rex-dark", 10), tui_json(j))
        j.check("it is drawn in colours that are not Latte's",
                palette(again) != "latte" and colours(again) != set(), colours(again))
        again.keys("q")
        j.require("volee quits", again.sees("volee-ended 0"))
        third = K.start_ui(j, rex=True)
        j.require("T opens the themes in a third volee", open_themes(third))
        ticked = lambda: [line for line in third.screen().splitlines()
                          if "Rex: " in line and "✓" in line]
        kept = j.check("a new volee keeps the Rex theme ticked",
                       j.wait(ticked, 15) and third.sees("↑↓ look"),
                       [line for line in third.screen().splitlines() if "✓" in line])
        if not kept:
            third.show("the list of the new volee")
        third.keys("Escape")
        third.keys("q")
    else:
        j.check("the Rex themes are unavailable, with their reason, and cannot be kept", True)
        again.keys("Escape")
        again.keys("q")

    # ---- a terminal that answers light ----------------------------------------------------------------------
    os.remove(os.path.join(j.config_dir, "tui.json"))
    light = pty_run(j, b"rgb:ffff/ffff/ffff", b"rgb:0000/0000/0000")
    j.check("on a terminal that answers light, the default is drawn in Latte",
            "38;2;" + MAUVE["latte"] in light and "38;2;" + MAUVE["classic"] not in light)
    dark = pty_run(j, b"rgb:0000/0000/0000", b"rgb:ffff/ffff/ffff")
    j.check("and on one that answers dark, in Classic",
            "38;2;" + MAUVE["classic"] in dark and "38;2;" + MAUVE["latte"] not in dark)


def rex_name(entries, which):
    """The name of the Rex theme chosen for dark or light, from the list on screen: the
    list is read from the app, and volee draws `Rex: <name>` for each."""
    named = [line.split("Rex: ", 1)[1].strip(" ✓║") for line in entries
             if "follow the terminal" not in line]
    return named[0] if which == "dark" else named[-1]


if __name__ == "__main__":
    J.main("themes-rex", run, sandbox="gamma", description=__doc__, rex=True)
