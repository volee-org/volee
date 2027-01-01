"""Themes from the command line and the interface.

`volee theme ls` lists every theme and whether it is available; `volee theme set <theme>`
for each of them, then the interface starts in it (the colour codes of its screen, one
line per theme, are different from the others'); the picker (`T`) keeps a theme in
tui.json; a `theme` written in config.lua afterwards holds, and one chosen over it wins:
`theme ls` and the picker say both.

No agent, no sandbox, no model.

    python3 journeys/themes_cli.py
"""
import json
import os
import re
import subprocess
import time

import common as C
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
    gone = [line for line in lines if line.strip() == "Rex themes · Rex.app not found"]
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
    printed, whole = {}, {}
    for name in usable:
        done = j.volee("theme", "set", name)
        j.check("`theme set {}` keeps it in tui.json".format(name),
                done.returncode == 0 and chosen() == name, done.stdout.strip() + done.stderr.strip())
        marked = [line for line in j.volee("theme", "ls").stdout.splitlines() if line.startswith("*")]
        j.check("`theme ls` marks {} and only it".format(name),
                len(marked) == 1 and marked[0].lstrip("* ").split()[0] == name, marked)
        ui = j.interface(cols=120, rows=30)
        if not (C.joined(ui) and ui.sees("no agent yet")):
            j.check("the interface starts in {}".format(name), False, ui.screen()[-300:])
            continue
        printed[name] = colours(ui)
        j.say("colours {:22} {}".format(name, printed[name][:150]))
        # Classic is Mocha but for its secondary text, which the empty screen has nowhere: the
        # list of the keys has it.
        ui.keys("?")
        ui.sees("EVERYWHERE", "esc close", timeout=10)
        whole[name] = printed[name] + " " + colours(ui)
        ui.keys("Escape")
        C.quits(ui)
        j.check("the interface starts in {} and ends cleanly".format(name), bool(printed[name]))

    j.check("every theme paints the screen in colours of its own, but for `auto` (which follows "
            "the terminal and so equals Classic or Latte)",
            len({v for k, v in whole.items() if k != "auto"}) == len(usable) - 1
            and whole.get("auto") in (whole.get("classic"), whole.get("catppuccin-latte")),
            {k: v[-150:] for k, v in whole.items()})

    # ---- the picker keeps a theme ------------------------------------------------------------------------------
    j.volee("theme", "set", "auto")
    ui = j.interface(cols=120, rows=30)
    ui.sees("no agent yet", timeout=30)
    ui.keys("Space", "u", "t")
    j.require("T lists the themes", ui.sees("theme", "Dracula", "↵ keep"))
    for _ in range(11):
        ui.keys("Down", pause=0.2)
    j.check("the cursor is on Dracula", any("▸ Dracula" in line for line in ui.screen().splitlines()),
            ui.screen()[-500:])
    ui.keys("Enter")
    j.check("↵ keeps it in tui.json", j.wait(lambda: chosen() == "dracula", 10), chosen())
    j.check("and the screen is in it", j.wait(lambda: colours(ui) == printed["dracula"], 10),
            colours(ui)[:100])
    C.quits(ui)

    # ---- over config.lua ---------------------------------------------------------------------------------------------
    j.config('theme = "nord",\n')
    listing = j.volee("theme", "ls")
    j.check("`theme ls` marks the theme of config.lua: dracula was chosen before that line",
            any(line.startswith("* nord") for line in listing.stdout.splitlines())
            and 'config.lua sets theme = "nord": `theme set` wins over it' in listing.stdout,
            listing.stdout[-200:])
    ui = j.interface(cols=120, rows=30)
    ui.sees("no agent yet", timeout=30)
    j.check("the interface starts in nord, not in the dracula of tui.json",
            colours(ui) == printed["nord"] != printed["dracula"], colours(ui)[:100])
    ui.keys("Space", "u", "t")
    j.require("the picker opens", ui.sees("theme", "Dracula"))
    j.check("the picker says what config.lua sets, and that ↵ wins over it",
            ui.sees('config.lua sets theme = "nord"', "wins over it"), ui.screen()[-600:])
    ui.keys("Enter")
    time.sleep(1)
    j.check("↵ on the theme of config.lua is no choice", chosen() == "dracula", chosen())
    C.quits(ui)
    done = j.volee("theme", "set", "gruvbox-dark")
    listing = j.volee("theme", "ls").stdout
    j.check("`theme set` wins over config.lua, and `theme ls` says both",
            done.returncode == 0 and chosen() == "gruvbox-dark"
            and any(line.startswith("* gruvbox-dark") for line in listing.splitlines())
            and 'config.lua says "nord"' in listing, done.stderr.strip() + listing[-200:])
    ui = j.interface(cols=120, rows=30)
    ui.sees("no agent yet", timeout=30)
    j.check("and the interface starts in it", colours(ui) == printed["gruvbox-dark"],
            colours(ui)[:100])
    C.quits(ui)
    rex_cases(j, printed)


NOT_FOUND = "Rex themes · Rex.app not found"


def rex_ids():
    """The ids of the two themes chosen in the person's own Rex, if any. `defaults` reads the
    person's preferences whatever HOME says, and the journey only reads: it gives its fixture
    themes these ids, so that the fixture's entries can be chosen."""
    found = []
    for key in ("darkThemeID", "lightThemeID"):
        done = subprocess.run(["/usr/bin/defaults", "read", "com.superlogical.rex",
                               "Workspace." + key], capture_output=True, text=True, check=False)
        found.append(done.stdout.strip() if done.returncode == 0 else "")
    return found


def rex_fixture(home, dark_id, light_id):
    """A Rex.app of invented themes under the journey's own home: only its theme file."""
    path = os.path.join(home, "Applications", "Rex.app", "Contents", "Resources",
                        "SuperUI_SuperDesignTokens.bundle", "Contents", "Resources", "themes.json")

    def theme(identifier, name, appearance, background, foreground):
        return {"id": identifier, "name": name, "appearance": appearance,
                "source": {"background": background, "foreground": foreground,
                           "ansi": ["#000000", "#cc3333", "#33cc33", "#cccc33", "#3333cc",
                                    "#cc33cc", "#33cccc", "#cccccc"]}}

    J.write_text(path, json.dumps([
        theme(dark_id, "Fixture Night", "dark", "#112233", "#abcdef"),
        theme(light_id, "Fixture Day", "light", "#f0f0e0", "#223344")]))
    return os.path.join(home, "Applications", "Rex.app")


def walk(ui):
    """Presses Down 14 times and returns how many different lines the cursor (`▸`) stood on;
    0 if it ever stood on the greyed Rex line or on two lines at once."""
    stood = set()
    for _ in range(14):
        ui.keys("Down", pause=0.25)
        on = [line.split("║")[1].strip() if "║" in line else line.strip()
              for line in ui.screen().splitlines() if "▸" in line]
        if len(on) != 1 or NOT_FOUND in on[0]:
            return 0
        stood.add(on[0])
    return len(stood)


def rex_cases(j, printed):
    """Without Rex the three Rex themes are one greyed line that cannot be chosen; with a Rex
    they stay, each as available or with its reason."""
    j.config()
    j.volee("theme", "set", "auto")
    app = os.path.join(j.home, "Applications", "Rex.app")
    if os.path.isdir("/Applications/Rex.app"):
        j.check("no Rex is installed under /Applications, so that `Rex not found` can be shown "
                "(skipped: one is, and a journey does not hide it)", True)
        return

    # ---- Rex is not found: one greyed line ------------------------------------------------------
    j.check("the journey's home holds no Rex.app", not os.path.exists(app))
    listing = j.volee("theme", "ls").stdout
    j.check("`theme ls` says once that Rex is not found, and lists no Rex entry",
            listing.count(NOT_FOUND) == 1 and not re.search(r"^[ *] rex", listing, re.MULTILINE),
            listing[-300:])
    j.check("and it is the last line, with no id beside it", listing.splitlines()[-1].strip() == NOT_FOUND)
    done = j.volee("theme", "set", "rex-dark")
    j.check("`theme set rex-dark` is refused: Rex is not found", done.returncode == 1
            and "Rex not found" in done.stderr and json.loads(J.read_text(os.path.join(j.config_dir, "tui.json"))).get("theme") == "auto",
            done.stderr.strip())

    ui = j.interface(cols=120, rows=34)
    ui.sees("no agent yet", timeout=30)
    ui.keys("Space", "u", "t")
    j.require("T opens the picker", ui.sees("theme", "Dracula"))
    shown = ui.screen()
    j.check("the picker has the one greyed line, and not three Rex entries",
            shown.count(NOT_FOUND) == 1 and "Rex: dark" not in shown and "Rex: light" not in shown,
            shown[-700:])
    j.check("the cursor never rests on it: it walks the 12 themes and comes round",
            walk(ui) == 12, "")
    C.quits(ui)

    os.remove(j.config_file)
    ui = j.interface(cols=120, rows=34)
    # "welcome to volee" is also the title of "Looking at this machine", where Enter is not
    # taken (the machine is being read): wait for what it found before going on.
    j.require("the guided start opens and shows what it found",
              ui.sees("welcome to volee · what it found", timeout=30))
    ui.keys("Enter")
    C.past_language(ui)
    j.require("its colours step", ui.sees("the colors of volee", "Dracula"))
    j.check("the colours step has the one greyed line too", ui.screen().count(NOT_FOUND) == 1
            and "Rex: dark" not in ui.screen(), ui.screen()[-600:])
    j.check("the cursor never rests on it there either: it walks the 12 themes and comes round",
            walk(ui) == 12, "")
    C.quits(ui)
    j.config()

    # ---- a Rex is found: its three entries stay -------------------------------------------------------
    dark_id, light_id = rex_ids()
    chosen_in_rex = bool(dark_id and light_id)
    rex_fixture(j.home, dark_id or "fixture-dark", light_id or "fixture-light")
    listing = j.volee("theme", "ls").stdout
    entries = [line for line in listing.splitlines() if re.match(r"^[ *] rex", line)]
    j.check("with a Rex, `theme ls` lists its three entries again, and no greyed line",
            [line.lstrip("* ").split()[0] for line in entries] == REX and NOT_FOUND not in listing,
            listing[-400:])
    if not chosen_in_rex:
        j.check("a Rex with no theme chosen in it says why on each entry (none chosen in Rex)",
                all("unavailable: none chosen in Rex" in line for line in entries), entries)
        return
    j.check("each entry is available",
            all("unavailable" not in line for line in entries), entries)
    j.check("their names are the Rex's, with `Rex:` before them",
            any("Rex: Fixture Night" in line for line in entries)
            and any("Rex: Fixture Day" in line for line in entries), entries)
    done = j.volee("theme", "set", "rex-dark")
    j.check("`theme set rex-dark` keeps it", done.returncode == 0, done.stderr.strip())
    ui = j.interface(cols=120, rows=34)
    ui.sees("no agent yet", timeout=30)
    codes = colours(ui)
    j.check("the interface starts in the Rex theme: its colours, none of the others'",
            "38;2;171;205;239" in codes and codes not in printed.values(), codes[:120])
    ui.keys("Space", "u", "t")
    j.check("the picker lists the three Rex entries, and no greyed line",
            ui.sees("Rex: follow the terminal", "Rex: Fixture Night", "Rex: Fixture Day")
            and NOT_FOUND not in ui.screen(), ui.screen()[-700:])
    C.quits(ui)
    j.volee("theme", "set", "auto")


if __name__ == "__main__":
    J.main("themes-cli", run, description=__doc__)
