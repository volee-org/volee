"""The settings of volee, changed where the person looks: the window `,` opens.

No agent: two interfaces side by side, a small one, the commands and the files.
- A change made in one window holds at once in the other, in `volee config ls` and in
  `settings.json`, and is in the Journal. `config.lua` is never written.
- Letting the lead answer is asked: anything but `y` is no. No command does it. Written in
  `settings.json` by something else, it does not count, and the Journal says so.
- A line `config.lua` sets shows what is written there and changes all the same: both are said,
  and `r` goes back to the file. A choice made before the line was written does not win.
- The theme chosen from a script with no terminal is on screen in both interfaces.
- A `settings.json` that is broken is left as it is, and said.
- The demo opens the same window and writes nothing.

    python3 journeys/settings.py
"""
import json
import os
import subprocess
import time

import common as C
import journey as J

TITLE = "settings of volee"


def files(j):
    """What the configuration directory holds, but config.lua."""
    names = [n for n in sorted(os.listdir(j.config_dir)) if n != "config.lua"]
    return {n: J.read_text(os.path.join(j.config_dir, n)) for n in names
            if os.path.isfile(os.path.join(j.config_dir, n))}


def row(j, name):
    """The line of `name` in `volee config ls`, in words."""
    for line in j.volee("config", "ls").stdout.splitlines():
        if line.split()[:1] == [name]:
            return line.split()
    return []


def line_of(ui, name):
    """The first line of the screen that holds `name`."""
    found = [line for line in ui.screen().splitlines() if name in line]
    return found[0] if found else ""


def down_to(ui, name):
    """Moves to the line `name`: the arrow stands beside it."""
    for _ in range(20):
        if ui.sees("▸ " + name, timeout=0.5):
            return True
        ui.keys("Down", pause=0.1)
    return False


def script(j, *args):
    """A command of a script of the person's: it has no terminal, unlike the journey."""
    return subprocess.run([j.binary, *args], env=j.env, cwd=j.workdir, stdin=subprocess.DEVNULL,
                          capture_output=True, text=True, check=False, timeout=60,
                          start_new_session=True)


def run(j):
    settings = os.path.join(j.config_dir, "settings.json")
    # The journey's own config.lua says notifications, sounds and reviews.
    j.config()
    written = J.read_text(j.config_file)
    j.require("the journey's daemon starts", j.start_daemon())
    one, two, small = j.interface(), j.interface(), j.interface()
    # The windows share the size of the first one until each has its own.
    for ui, cols, rows in ((two, 120, 40), (small, 80, 24)):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
    for ui in (one, two, small):
        j.require("an interface is up", C.joined(ui))
        ui.keys(",")
        j.require("`,` opens the settings", ui.sees(TITLE, "WHO DECIDES", "the lead answers for me"),
                  ui.screen())
    one.show("the settings, 200 columns")
    small.show("the settings, 80 columns")

    # ---- 1. one change, everywhere at once --------------------------------------------------
    j.require("the arrows go to the reports, on both",
              down_to(one, "reports") and down_to(two, "reports"), one.screen())
    j.check("the reports wake by default", "wake" in line_of(two, "▸ reports"), two.screen())
    one.keys("Right")
    j.check("the line says the new value, chosen here", one.sees("✓ reports: wait")
            and "chosen here" in line_of(one, "▸ reports"), one.screen())
    j.check("the other interface says it too, untouched",
            j.wait(lambda: "wait" in line_of(two, "▸ reports"), 10), two.screen())
    j.check("so does `volee config ls`", row(j, "reports")[1:4] == ["wait", "chosen", "in"],
            row(j, "reports"))
    j.check("settings.json keeps it",
            json.loads(J.read_text(settings) or "{}").get("reports", {}).get("wake") is False,
            J.read_text(settings))
    one.keys("r")
    j.check("`r` puts the default back, on both", j.wait(
        lambda: "wake" in line_of(two, "▸ reports") and "default" in line_of(one, "▸ reports"), 10),
        (line_of(one, "▸ reports"), line_of(two, "▸ reports")))

    # ---- 1b. the explanation of a change, and the language of the AI ----------------------------
    j.require("the arrows go to the explanation of a change", down_to(one, "explanation of a change"),
              one.screen())
    j.check("it is only on a key by default, and says what each value spends",
            "only on a key" in line_of(one, "▸ explanation of a change")
            and one.sees("It uses your quota", "when several parts: written ahead of time",
                         "always: written ahead of time"), one.screen())
    one.show("the explanation of a change, 200 columns")
    one.keys("Right")
    j.check("the arrow goes to the second value, chosen here",
            one.sees("✓ explanation of a change: when several parts")
            and "chosen here" in line_of(one, "▸ explanation of a change"), one.screen())
    j.check("`volee config ls` and settings.json keep it",
            j.wait(lambda: row(j, "review.explain")[1:2] == ["several_parts"], 10)
            and json.loads(J.read_text(settings) or "{}").get("review", {}).get("explain")
            == "several_parts", (row(j, "review.explain"), J.read_text(settings)))
    one.keys("r")
    j.check("`r` puts the default back", j.wait(
        lambda: "only on a key" in line_of(one, "▸ explanation of a change")
        and "default" in line_of(one, "▸ explanation of a change"), 10),
        line_of(one, "▸ explanation of a change"))

    j.require("the arrows go to the language of the AI",
              down_to(one, "language of the AI") and down_to(two, "language of the AI"),
              one.screen())
    j.check("with no choice it is a guess, said to be one, with where it comes from",
            "a guess" in line_of(one, "▸ language of the AI")
            and one.sees("Where the guess comes from", "the language setting of Claude Code"),
            one.screen())
    one.show("the language of the AI, a guess, 200 columns")
    one.keys("Right")
    j.check("the arrows change nothing there: a language is typed",
            "a guess" in line_of(one, "▸ language of the AI"), one.screen())
    one.keys("Enter")
    j.require("Enter opens the field on the line", one.sees("▏", "type the language", "⌫ erase"),
              one.screen())
    one.keys(*["Backspace"] * 12, pause=0.05)
    one.type("q,Deutsch")
    j.check("`q` and `,` are text there: the window is still open",
            one.sees("q,Deutsch▏", TITLE), one.screen())
    one.keys(*["Backspace"] * 9, pause=0.05)
    one.keys("Enter")
    j.check("an empty name is refused with its reason, and nothing is kept",
            one.sees("▏") and "language" not in json.loads(J.read_text(settings) or "{}").get("ai", {}),
            one.screen())
    one.type("Deutsch")
    one.keys("Enter")
    j.check("Enter keeps what is typed as the person's choice",
            one.sees("✓ language of the AI: Deutsch, your choice")
            and "chosen by you" in line_of(one, "▸ language of the AI"), one.screen())
    j.check("the other interface says it too, untouched", j.wait(
        lambda: "Deutsch" in line_of(two, "▸ language of the AI")
        and "chosen by you" in line_of(two, "▸ language of the AI"), 10), two.screen())
    said = j.volee("language").stdout
    j.check("`volee language` and settings.json say the same",
            "Deutsch" in said and "chosen by you" in said
            and json.loads(J.read_text(settings) or "{}").get("ai", {}).get("language") == "Deutsch",
            (said, J.read_text(settings)))
    one.show("the language of the AI, chosen, 200 columns")
    one.keys("Enter")
    one.type("x")
    one.keys("Escape")
    j.check("esc leaves the line as it was, and the window open",
            one.sees(TITLE) and "Deutsch " in line_of(one, "▸ language of the AI")
            and "Deutschx" not in one.screen(), one.screen())
    one.keys("r")
    j.check("`r` goes back to the guess, on both", j.wait(
        lambda: "a guess" in line_of(one, "▸ language of the AI")
        and "a guess" in line_of(two, "▸ language of the AI"), 10),
        (line_of(one, "▸ language of the AI"), line_of(two, "▸ language of the AI")))

    # ---- 2. the lead's answers -----------------------------------------------------------------
    j.require("the arrows go to the first line", down_to(one, "the lead answers for me"))
    one.keys("Right")
    j.check("turning it on is asked, with what it can never do",
            one.sees("Let the lead answer in your", "It can never accept"), one.screen())
    one.keys("Enter")
    j.check("anything but `y` is no", one.lacks("Let the lead answer in your")
            and row(j, "lead.answers")[1:2] == ["off"], row(j, "lead.answers"))
    done = j.volee("config", "set", "lead.answers", "on")
    j.check("no command does it", done.returncode == 1 and "refused" in done.stderr
            and row(j, "lead.answers")[1:2] == ["off"], done.stderr)
    # By a hand that is not volee's.
    before = json.loads(J.read_text(settings) or "{}")
    J.write_text(settings, json.dumps(dict(before, lead={"answers": True}, mine=1)))
    said = j.volee("config", "ls").stdout
    j.check("written in the file by something else, it does not count, and that is said",
            row(j, "lead.answers")[1:2] == ["off"] and "not chosen in volee" in said, said[:400])
    one.keys("Right", "y")
    j.check("`y` turns it on", j.wait(lambda: row(j, "lead.answers")[1:2] == ["on"], 10),
            row(j, "lead.answers"))
    j.check("on the small screen too", j.wait(
        lambda: " on " in line_of(small, "the lead answers for me"), 10), small.screen())
    j.check("what volee does not know in the file is kept",
            json.loads(J.read_text(settings)).get("mine") == 1, J.read_text(settings))
    one.keys("Right")
    j.check("turning it off is not asked", j.wait(
        lambda: row(j, "lead.answers")[1:2] == ["off"], 10), row(j, "lead.answers"))

    # ---- 3. what config.lua sets ----------------------------------------------------------------
    j.config("  reports = { wake = false },\n")
    j.require("the arrows go to the reports", down_to(one, "reports"))
    j.check("the line says config.lua, and what is written there",
            one.sees("reports = { wake = false }", timeout=20)
            and "config.lua" in line_of(one, "▸ reports"), one.screen())
    one.keys("Right", "Right")
    j.check("it changes here, and both are said", one.sees('config.lua says "wait"')
            and j.wait(lambda: row(j, "reports")[1:4] == ["wake", "chosen", "in"], 10)
            and "config.lua says wait" in j.volee("config", "ls").stdout, row(j, "reports"))
    one.keys("r")
    j.check("`r` goes back to what the file says", j.wait(
        lambda: row(j, "reports")[1:3] == ["wait", "config.lua,"], 10), row(j, "reports"))
    held = J.read_text(j.config_file)
    # The lead: a "no" there, and marks written by a hand that is not volee's.
    j.config("  lead = { answers = false },\n")
    kept = J.read_text(settings)
    J.write_text(settings, json.dumps(dict(json.loads(kept or "{}"), lead={"answers": True},
                                           over_config_lua={"lead.answers": True})))
    j.check("a mark written by something else gives no right over it", j.wait(
        lambda: row(j, "lead.answers")[1:2] == ["off"], 10)
        and "not chosen in volee over" in j.volee("config", "ls").stdout, row(j, "lead.answers"))
    J.write_text(settings, kept)
    j.config()
    j.check("volee wrote nothing in config.lua", "wake = false" in held
            and J.read_text(j.config_file) == written, held)
    j.check("the line gone, it changes again with no restart", j.wait(
        lambda: "default" in line_of(one, "▸ reports"), 20), line_of(one, "▸ reports"))
    one.keys("Right")
    j.check("and does", j.wait(lambda: row(j, "reports")[1:2] == ["wait"], 10), row(j, "reports"))

    # ---- 4. a script of the person's ------------------------------------------------------------
    j.require("both windows are on the theme", down_to(one, "theme") and down_to(two, "theme"))
    done = script(j, "theme", "set", "nord")
    j.check("a script with no terminal changes the theme", done.returncode == 0, done.stderr)
    for ui in (one, two):
        j.check("an open interface follows it",
                j.wait(lambda ui=ui: "nord" in line_of(ui, "▸ theme"), 10), ui.screen())
    done = script(j, "config", "set", "reports", "none")
    j.check("it changes nothing that decides", done.returncode == 1
            and row(j, "reports")[1:2] == ["wait"], done.stderr)

    # ---- 5. a broken file ------------------------------------------------------------------------
    good = J.read_text(settings)
    j.require("the arrows go to the reports", down_to(one, "reports"))
    J.write_text(settings, "{ broken")
    one.keys("Right")
    j.check("a change is refused, and the file is left as it is",
            one.sees("nothing changed") and J.read_text(settings) == "{ broken", one.screen())
    J.write_text(settings, good)

    # ---- 6. the Journal ----------------------------------------------------------------------------
    one.keys("Escape", "J")
    one.show("the Journal")
    j.check("the Journal says who changed what",
            one.sees("lead.answers: off → on, in volee", timeout=20), one.screen())
    j.check("and what did not go through volee", one.sees("not chosen in volee"), one.screen())
    two.keys("Escape")
    small.keys("Escape")
    for ui in (one, two, small):
        j.check("q quits", C.quits(ui), ui.screen())

    # ---- 7. the demo --------------------------------------------------------------------------------
    kept = files(j)
    demo = j.interface("demo")
    j.require("the demo is up", demo.sees("DEMO"))
    demo.keys(",")
    j.require("it opens the settings", demo.sees(TITLE), demo.screen())
    j.require("the arrows go to the reports", down_to(demo, "reports"))
    demo.keys("Right")
    j.check("a line changes there", demo.sees("✓ reports: wait"), demo.screen())
    j.check("q quits it", C.quits(demo), demo.screen())
    j.check("and nothing is written", files(j) == kept, files(j))

    # ---- 8. the language asked once: passed, it is never asked again -------------------------------
    # The harness answers that question for every journey: here nobody did.
    asked = os.path.join(j.config_dir, "settings.json")
    kept = json.loads(J.read_text(asked) or "{}")
    kept.pop("ai", None)
    with open(asked, "w") as out:
        json.dump(kept, out)
    # It waits for a tree that has an agent: one idle session, no model asked.
    j.agent("seen", hooks=False, sources="project")
    once = j.interface()
    j.require("an install that existed is asked the language of the AI once, over the tree",
              once.sees("The language of the AI · asked once", "esc keep the guess", timeout=40),
              once.screen())
    j.check("the bar names the mode and does not say that esc closes",
            once.sees("ASKED ONCE") and "esc close" not in once.screen(), once.screen())
    once.keys("Escape")
    j.check("esc keeps the guess and says so", once.sees("the guess is kept, as a guess"),
            once.screen())
    j.check("the daemon recorded that it was passed",
            j.wait(lambda: "skipped" in (J.read_text(asked) or ""), 10), J.read_text(asked))
    j.check("q quits", C.quits(once), once.screen())
    again = j.interface()
    j.require("a new interface is up", C.joined(again), again.screen())
    time.sleep(4)
    j.check("a new interface does not ask again", "asked once" not in again.screen(),
            again.screen())
    j.check("q quits", C.quits(again), again.screen())


if __name__ == "__main__":
    J.main("settings", run, description=__doc__)
