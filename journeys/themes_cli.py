"""Themes from the command line and the interface.

`volee theme ls` lists every theme and whether it is available; `volee theme set <theme>`
for each of them, then the interface starts in it (the colour codes of its screen, one
line per theme, are different from the others'); the picker (`T`) keeps a theme in
tui.json; and a `theme` in config.lua wins over tui.json, which `theme ls`, `theme set`
and the picker all say.

No agent, no sandbox, no model.

    python3 journeys/themes_cli.py
"""
import json
import os
import re
import time

import journey as J

THEMES = ["auto", "classic", "catppuccin-latte", "catppuccin-frappe", "catppuccin-macchiato",
          "catppuccin-mocha", "tokyo-night", "tokyo-night-light", "gruvbox-dark",
          "gruvbox-light", "nord", "dracula"]
REX = ["rex", "rex-dark", "rex-light"]
SGR = re.compile(r"\x1b\[[0-9;]*m")


def colours(ui):
    """One line of colour codes for the screen: every distinct code, in order of first use."""
    seen = []
    for code in SGR.findall(ui.ansi()):
        if code not in seen and code not in ("\x1b[0m", "\x1b[39m", "\x1b[1m", "\x1b[22m"):
            seen.append(code)
    return " ".join(code[2:-1] for code in seen)


def run(j):
    tui_json = os.path.join(j.config_dir, "tui.json")

    def chosen():
        try:
            return json.loads(J.read_text(tui_json) or "{}").get("theme")
        except json.JSONDecodeError:
            return None

    # ---- the list --------------------------------------------------------------------------------------
    listed = j.volee("theme", "ls")
    lines = listed.stdout.splitlines()
    gone = [line for line in lines if line.strip() == "Rex themes · Rex not found"]
    ids = [line.lstrip("* ").split()[0] for line in lines
           if line.strip() and "wins" not in line and line not in gone]
    # Without Rex its three entries are one greyed line; with Rex they stay as they are.
    j.check("`theme ls` lists every theme, in order, then the Rex ones (or the one line saying Rex is missing)",
            ids == THEMES + REX if not gone else ids == THEMES, ids)
    j.check("without Rex the line says so once, and no Rex entry is listed",
            not gone or (len(gone) == 1 and not any(i in REX for i in ids)), lines)
    j.check("every line has a name beside its id",
            all(len(line.lstrip("* ").split()) >= 2 for line in lines if line.strip()), lines)
    j.check("the one in use is marked, and it is `auto` at the start",
            [line for line in lines if line.startswith("*")] == [
                next(line for line in lines if line.startswith("* auto"))])
    rex = [line for line in lines if line.split()[-1:] and line.lstrip("* ").startswith("rex")]
    available = {line.lstrip("* ").split()[0]: "unavailable" not in line for line in rex}
    if gone:
        available = {name: False for name in REX}
    j.check("a Rex theme says whether it is available, and why when it is not",
            all(("unavailable: " in line) != available[line.lstrip("* ").split()[0]] for line in rex),
            rex)
    usable = THEMES + [name for name in REX if available.get(name)]
    for name in REX:
        if not available.get(name):
            done = j.volee("theme", "set", name)
            j.check("`theme set {}` is refused with the reason, and writes nothing".format(name),
                    done.returncode == 1 and "unavailable" in done.stderr and chosen() is None,
                    done.stderr.strip())
    done = j.volee("theme", "set", "nope")
    j.check("an unknown theme is refused", done.returncode == 1 and 'no theme "nope"' in done.stderr,
            done.stderr.strip())

    # ---- each theme: set it, start the interface in it ------------------------------------------------------
    j.require("the journey's daemon starts", j.start_daemon())
    printed = {}
    for name in usable:
        done = j.volee("theme", "set", name)
        j.check("`theme set {}` keeps it in tui.json".format(name),
                done.returncode == 0 and chosen() == name, done.stdout.strip() + done.stderr.strip())
        marked = [line for line in j.volee("theme", "ls").stdout.splitlines() if line.startswith("*")]
        j.check("`theme ls` marks {} and only it".format(name),
                len(marked) == 1 and marked[0].lstrip("* ").split()[0] == name, marked)
        ui = j.interface(cols=120, rows=30)
        if not ui.sees("no agent yet", "daemon ok", timeout=30):
            j.check("the interface starts in {}".format(name), False, ui.screen()[-300:])
            continue
        printed[name] = colours(ui)
        j.say("colours {:22} {}".format(name, printed[name][:150]))
        ui.keys("q")
        ui.sees("volee-ended 0")
        j.check("the interface starts in {} and ends cleanly".format(name), bool(printed[name]))

    j.check("every theme paints the screen in colours of its own, but for `auto` (which follows "
            "the terminal and so equals Classic or Latte)",
            len({v for k, v in printed.items() if k != "auto"}) == len(printed) - 1
            and printed.get("auto") in (printed.get("classic"), printed.get("catppuccin-latte")),
            {k: v[:40] for k, v in printed.items()})

    # ---- the picker keeps a theme ------------------------------------------------------------------------------
    j.volee("theme", "set", "auto")
    ui = j.interface(cols=120, rows=30)
    ui.sees("no agent yet", timeout=30)
    ui.keys("T")
    j.require("T lists the themes", ui.sees("theme", "Dracula", "↵ keep"))
    for _ in range(11):
        ui.keys("Down", pause=0.2)
    j.check("the cursor is on Dracula", any("▸ Dracula" in line for line in ui.screen().splitlines()),
            ui.screen()[-500:])
    ui.keys("Enter")
    j.check("↵ keeps it in tui.json", j.wait(lambda: chosen() == "dracula", 10), chosen())
    j.check("and the screen is in it", j.wait(lambda: colours(ui) == printed["dracula"], 10),
            colours(ui)[:100])
    ui.keys("q")
    ui.sees("volee-ended 0")

    # ---- config.lua wins ---------------------------------------------------------------------------------------------
    j.config('theme = "nord",\n')
    listing = j.volee("theme", "ls")
    j.check("`theme ls` marks the theme of config.lua and says it wins",
            any(line.startswith("* nord") for line in listing.stdout.splitlines())
            and 'config.lua sets theme = "nord": it wins over `theme set`' in listing.stdout,
            listing.stdout[-200:])
    done = j.volee("theme", "set", "gruvbox-dark")
    j.check("`theme set` is refused, and says to change it in config.lua",
            done.returncode == 1 and "which wins: change it there" in done.stderr
            and chosen() == "dracula", done.stderr.strip())
    ui = j.interface(cols=120, rows=30)
    ui.sees("no agent yet", timeout=30)
    j.check("the interface starts in nord, not in the dracula of tui.json",
            colours(ui) == printed["nord"] != printed["dracula"], colours(ui)[:100])
    ui.keys("T")
    j.require("the picker opens", ui.sees("theme", "Dracula"))
    j.check("the picker says config.lua wins and that ↵ will not keep the choice",
            ui.sees('config.lua sets theme = "nord"', "it wins"), ui.screen()[-600:])
    ui.keys("Down")
    ui.keys("Enter")
    time.sleep(1)
    j.check("↵ in the picker changes nothing in tui.json", chosen() == "dracula", chosen())
    ui.keys("q")
    ui.sees("volee-ended 0")


if __name__ == "__main__":
    J.main("themes-cli", run, description=__doc__)
