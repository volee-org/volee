"""First run: an empty home, and the guided start in a few choices.

The setup opens by itself, says what it found on the machine, asks for the colors, once what
volee does of good practice by itself (the cursor on "volee proposes"), and two
choices (connect the AIs, the automatic review), writes them only after Enter then y, then
offers the AIs; by hand, it lists the project a session runs in. Nothing is written in a
repository, and the connection goes in the account settings of the journey's own home.
No model is asked anything: one idle haiku session is there to be found.

    python3 journeys/first_run.py
"""
import glob
import json
import os
import time
import re

import common as C
import journey as J
import nomux as N


def run(j):
    box = j.sandbox
    others = [path for path in glob.glob(os.path.join(J.SANDBOXES, "*"))
              if os.path.realpath(path) != box.path]

    # The connection goes in the settings of the journey's own home, never the person's.
    account = os.path.join(j.home, ".claude", "settings.json")
    j.env["CLAUDE_CONFIG_DIR"] = os.path.join(j.home, ".claude")
    j._write_wrapper()
    real = J.digest(J.ACCOUNT_SETTINGS)
    repos_file = os.path.join(j.config_dir, "repos.json")

    # An empty home has no config.lua, so its daemon would listen on volee's default
    # port, where the person's own daemon may be. The journey's daemon starts with a
    # config.lua that sets only a free port, which is then removed: what the interface
    # sees is a first run.
    j.require("a daemon of the journey starts, on a hook port of its own", j.start_daemon(),
              "port {}".format(j.port))
    os.remove(j.config_file)
    # The harness passed the question of the language for every journey: this one plays it.
    os.remove(os.path.join(j.config_dir, "settings.json"))

    def nothing_written(when):
        config = os.path.exists(j.config_file)
        hooks = J.read_text(box.hooks_file) != box.hooks_before
        j.check("nothing is written " + when, not config and not hooks
                and not os.path.exists(repos_file) and not os.path.exists(account),
                "config.lua {} · hooks {}".format("written" if config else "absent",
                                                 "changed" if hooks else "unchanged"))

    agent = j.agent("seen", hooks=False, sources="project")
    # q on the very first screen leaves volee, and does not mark the start as seen: it
    # comes back by itself next time.
    reflex = j.interface(cwd=box.path)
    j.require("the setup opens on the language of the AI, asked first",
              reflex.sees("the language of the AI · asked first", timeout=30))
    time.sleep(2)
    # A letter is text in that field: ctrl+c leaves from there, and the keys say so.
    j.check("the keys of the first screen say how to leave", reflex.sees("esc pass   ctrl+c quit"),
            reflex.screen())
    reflex.keys("ctrl+c")
    j.check("ctrl+c on the very first screen leaves volee", reflex.sees("volee-ended", timeout=15))
    nothing_written("after ctrl+c on the first screen")
    reflex = j.interface(cwd=box.path)
    j.require("it opens on the language again",
              reflex.sees("the language of the AI · asked first", timeout=30))
    time.sleep(2)
    reflex.keys("Escape")
    j.require("esc passes the step, not the setup", reflex.sees("welcome to volee · what it found"))
    time.sleep(2)
    reflex.keys("q")
    j.check("q leaves volee", reflex.sees("volee-ended", timeout=15))
    j.check("q did not mark the setup as seen",
            not os.path.exists(os.path.join(j.state_dir, "setup-seen")))
    ui = j.interface(cwd=box.path)
    # The language of the AI, asked first: a field, every letter is text, nothing is kept yet.
    j.require("the setup opens by itself on an empty home, on the language of the AI",
              ui.sees("the language of the AI · asked first", "1 of 6", "esc pass",
                      timeout=30), ui.screen())
    time.sleep(2)
    j.check("it says what the language is the language of, and what it is not",
            ui.sees("what your lead and your agents answer", "its screens stay in English",
                    "its names are never translated"), ui.screen())
    j.check("with nothing to guess from, the field says English and the line says it is a guess",
            ui.sees("▸ English▏", "nothing says another language, so English"), ui.screen())
    ui.show("the language of the AI, 200x50")
    ui.keys(*["Backspace"] * 12, pause=0.05)
    ui.type("q Deutsch")
    j.check("a letter that is a key elsewhere is text there: q does not leave volee",
            ui.sees("▸ q Deutsch▏"), ui.screen())
    ui.keys(*["Backspace"] * 9, pause=0.05)
    ui.keys("Enter")
    j.check("an empty name is not kept, and the field says why",
            ui.sees("the language of the AI · asked first")
            and ui.lacks("what it found", timeout=1), ui.screen())
    ui.type("Deutsch")
    j.require("the keys name what Enter would keep", ui.sees("↵ keep “Deutsch”"), ui.screen())
    ui.keys("Enter")
    j.require("Enter goes on to what volee found",
              ui.sees("welcome to volee · what it found", "2 of 6", timeout=30), ui.screen())
    ui.keys("Left")
    j.check("← comes back to the field, which kept what was typed", ui.sees("▸ Deutsch▏"),
            ui.screen())
    ui.keys("Enter")
    j.require("and Enter comes back to what volee found",
              ui.sees("welcome to volee · what it found"))
    lines = ui.screen().splitlines()
    j.check("it says which Claude Code and multiplexer it found",
            any("✓ Claude Code" in line for line in lines)
            and any("tmux (volee runs in it)" in line for line in lines))
    j.check("it offers no path to type", "add a path" not in ui.screen())
    # The detection reads the journey's own home: the history of the person's real
    # projects must not reach the screen, only the sandboxes.
    foreign = [line.strip() for line in ui.screen().splitlines()
               if re.search(r"(~|/Users/[^/ ]+)/(Developer|Documents|Desktop)/", line)
               and os.path.basename(os.path.dirname(J.SANDBOXES + "/x")) not in line
               and "sandbox" not in line]
    j.check("no path outside the sandboxes is on the detection screen", not foreign, foreign[:3])
    nothing_written("while the machine is shown")

    ui.keys("Enter")
    j.require("Enter offers the colors, with a preview", ui.sees("the colors of volee", "3 of 6"))
    ui.keys("Enter")
    # Good practice, asked once. Enter alone is not a choice made on purpose: the cursor is
    # on "volee proposes", never on "volee looks after it".
    j.require("Enter keeps them and asks what volee does by itself, once",
              ui.sees("good practice · asked once", "4 of 6"), ui.screen())
    asked = ui.screen()
    j.check("the cursor is on `volee proposes`", "▸ volee proposes" in asked
            and "▸ volee looks after it" not in asked and "▸ never" not in asked, asked)
    j.check("each position says in one line what volee will do",
            all(words in asked for words in (
                "It does what costs you nothing, and tells you in the Journal",
                "It does nothing by itself: it advises at a calm moment",
                "Nothing is done, nothing is said.")), asked)
    ui.show("good practice, 200x50")
    j.tmux("resize-window", "-t", ui.window, "-x", "80", "-y", "24")
    time.sleep(0.8)
    small = ui.screen()
    j.check("at 80x24 the three positions and the cursor are there",
            "▸ volee proposes" in small and "volee looks after it" in small
            and "never" in small and "keep" in small, small)
    ui.show("good practice, 80x24")
    j.tmux("resize-window", "-t", ui.window, "-x", "200", "-y", "50")
    time.sleep(0.8)
    nothing_written("while that question waits")
    ui.keys("Enter")
    j.require("Enter keeps it and shows the choices", ui.sees("your choices", j.config_file.replace(j.home, "~")))
    j.check("connecting the AIs is ticked",
            any("[x]" in line and "connect volee to" in line for line in ui.screen().splitlines()))
    j.check("the automatic review is not",
            any("[ ]" in line and "review every finished work" in line
                for line in ui.screen().splitlines()))
    nothing_written("with the choices on screen")

    ui.keys("Enter")
    j.require("Enter asks before writing", ui.sees("Write 4 changes?"))
    j.check("what is to be written says what Enter kept: volee proposes",
            "good practice, volee proposes" in ui.screen(), ui.screen())
    j.check("and the language that was typed",
            "the language of the AI, “Deutsch”" in ui.screen(), ui.screen())
    nothing_written("while the question waits")
    ui.keys("n")
    j.check("another key than y takes the question away", ui.lacks("Write 4 changes?"))
    nothing_written("after that key")

    ui.keys("Enter")
    j.require("the question comes back", ui.sees("Write 4 changes?"))
    ui.keys("y")
    j.require("y writes and says so",
              ui.sees("choose your AI", "config.lua written", "volee is connected", timeout=30))

    written = J.read_text(j.config_file) or ""
    j.check("config.lua holds no project", box.path not in written
            and "repos = {" not in written, written[-200:])
    settings = json.loads(J.read_text(os.path.join(j.config_dir, "settings.json")) or "{}")
    j.say("settings.json: {}".format(settings))
    j.check("the language typed is kept as the person's choice",
            (settings.get("ai") or {}).get("language") == "Deutsch", settings)
    said = j.volee("language").stdout
    j.check("`volee language` says it is chosen, not guessed",
            "Deutsch" in said and "chosen by you" in said and "a guess" not in said, said)
    j.check("Enter alone wrote `propose`, not `look_after`",
            "propose" in json.dumps(settings.get("practice")) and "look_after" not in
            json.dumps(settings), settings)
    j.check("the automatic review is off, with nothing written: nobody chose it",
            "review" not in settings and "review =" not in written and any(
                line.split()[:3] == ["review.auto", "off", "default"]
                for line in j.volee("config", "ls").stdout.splitlines()), settings)
    checked = j.volee("config", "check")
    j.check("`volee config check` accepts it",
            checked.returncode == 0 and "is valid" in checked.stdout,
            (checked.stdout + checked.stderr).strip()[:200])
    token = (J.read_text(os.path.join(j.state_dir, "hook-token")) or "").strip()
    try:
        entry = json.loads(J.read_text(account))["hooks"]["PermissionRequest"][0]["hooks"][0]
    except (TypeError, KeyError, IndexError, json.JSONDecodeError):
        entry = {}
    j.check("the account hooks are volee's command, on this volee's state",
            " hook PermissionRequest" in str(entry.get("command", ""))
            and j.state_dir in str(entry.get("command", "")), entry.get("command"))
    j.check("no repository got a settings file of its own",
            J.read_text(box.hooks_file) == box.hooks_before and not [
                path for path in others
                if os.path.exists(os.path.join(path, ".claude", "settings.local.json"))
                and token in (J.read_text(os.path.join(path, ".claude", "settings.local.json")) or "")])
    j.check("the person's own ~/.claude/settings.json did not change", J.account_left_alone(real))
    j.config()  # the journey's own config.lua says the hook port again

    # That step came by itself: volee holds the keys for a moment and says so (ADR 0041). A key
    # it says it held is pressed again, as a person does; one that does nothing else is a failure.
    def taken():
        ui.keys("m")
        answer = j.wait(lambda: next((words for words in ("your projects ·", "just changed")
                                      if words in ui.screen()), None), 15)
        return answer != "just changed" or not ui.lacks("just changed")
    j.wait(taken, 30)
    j.require("m lists the projects volee saw, the one a session runs in ticked",
              ui.sees("your projects", os.path.basename(box.path)[:10]))
    j.check("it is ticked", any("[x]" in line and "] " + os.path.basename(box.path)[:10] in line
                                for line in ui.screen().splitlines()), ui.screen()[-600:])
    ui.keys("Enter")
    j.require("one Enter lists it, and the sessions step then ends the setup", N.to_end(j, ui))
    j.check("repos.json names the sandbox, only the sandbox",
            box.path in (J.read_text(repos_file) or "")
            and not any(path in (J.read_text(repos_file) or "") for path in others))
    j.check("the person's own ~/.claude/settings.json still did not change", J.account_left_alone(real))

    time.sleep(1)  # The screen came by itself: a key of the first half second is not taken.
    ui.keys("Enter")
    j.check("Enter closes the setup on the sessions",
            ui.lacks("you're set") and C.joined(ui) and ui.sees(agent.name))
    j.require("q quits", C.quits(ui))

    again = j.interface(cwd=box.path)
    j.require("volee opens again", C.joined(again) and again.sees(agent.name, timeout=30))
    j.check("the setup does not open by itself a second time",
            "welcome to volee" not in (again.still(quiet=2) or again.screen()))
    # A second start: the question is not asked again, and what was chosen is not changed.
    chosen = J.read_text(os.path.join(j.config_dir, "settings.json"))
    again.keys("Space", "u", "s")
    j.require("the setup opened by hand is the page of the projects",
              again.sees("setup · projects", timeout=20), again.screen())
    j.check("good practice is not asked again", "good practice" not in again.screen(),
            again.screen())
    again.keys("Escape")
    j.require("q quits", C.quits(again))
    j.stop_daemon()
    j.require("the daemon starts a second time", j.start_daemon())
    third = j.interface(cwd=box.path)
    j.require("volee opens a third time", C.joined(third) and third.sees(agent.name, timeout=30))
    shown = third.still(quiet=2) or third.screen()
    j.check("nothing is asked, and the setting is as it was chosen",
            "welcome to volee" not in shown and "good practice" not in shown
            and J.read_text(os.path.join(j.config_dir, "settings.json")) == chosen,
            J.read_text(os.path.join(j.config_dir, "settings.json")))


if __name__ == "__main__":
    J.main("first-run", run, sandbox="beta", description=__doc__)
