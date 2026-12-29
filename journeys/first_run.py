"""First run: an empty home, and the guided start in a few choices.

The setup opens by itself, says what it found on the machine, asks for the colors and two
choices (connect the AIs, the automatic review), writes them only after Enter then y, then
offers the AIs; by hand, it lists the project a session runs in. Nothing is written in a
repository, and the connection goes in the account settings of the journey's own home.
No model is asked anything: one idle haiku session is there to be found.

    python3 journeys/first_run.py
"""
import glob
import hashlib
import json
import os
import time
import re

import common as C
import journey as J
import nomux as N


def digest(path):
    try:
        with open(path, "rb") as file:
            return hashlib.sha256(file.read()).hexdigest()
    except OSError:
        return None


def run(j):
    box = j.sandbox
    others = [path for path in glob.glob(os.path.join(J.SANDBOXES, "*"))
              if os.path.realpath(path) != box.path]

    # The connection goes in the settings of the journey's own home, never the person's.
    account = os.path.join(j.home, ".claude", "settings.json")
    j.env["CLAUDE_CONFIG_DIR"] = os.path.join(j.home, ".claude")
    j._write_wrapper()
    real = digest(J.ACCOUNT_SETTINGS)
    repos_file = os.path.join(j.config_dir, "repos.json")

    # An empty home has no config.lua, so its daemon would listen on volee's default
    # port, where the person's own daemon may be. The journey's daemon starts with a
    # config.lua that sets only a free port, which is then removed: what the interface
    # sees is a first run.
    j.require("a daemon of the journey starts, on a hook port of its own", j.start_daemon(),
              "port {}".format(j.port))
    os.remove(j.config_file)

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
    j.require("the setup opens", reflex.sees("welcome to volee", timeout=30))
    time.sleep(2)
    reflex.keys("q")
    j.check("q leaves volee", reflex.sees("volee-ended", timeout=15))
    j.check("q did not mark the setup as seen",
            not os.path.exists(os.path.join(j.state_dir, "setup-seen")))
    ui = j.interface(cwd=box.path)
    j.require("the setup opens by itself on an empty home",
              ui.sees("welcome to volee · what it found", timeout=30))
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
    j.require("Enter offers the colors, with a preview", ui.sees("the colors of volee"))
    ui.keys("Enter")
    j.require("Enter keeps them and shows the choices", ui.sees("your choices", j.config_file.replace(j.home, "~")))
    j.check("connecting the AIs is ticked",
            any("[x]" in line and "connect volee to" in line for line in ui.screen().splitlines()))
    j.check("the automatic review is not",
            any("[ ]" in line and "review every finished work" in line
                for line in ui.screen().splitlines()))
    nothing_written("with the choices on screen")

    ui.keys("Enter")
    j.require("Enter asks before writing", ui.sees("Write 2 changes?"))
    nothing_written("while the question waits")
    ui.keys("n")
    j.check("another key than y takes the question away", ui.lacks("Write 2 changes?"))
    nothing_written("after that key")

    ui.keys("Enter")
    j.require("the question comes back", ui.sees("Write 2 changes?"))
    ui.keys("y")
    j.require("y writes and says so",
              ui.sees("choose your AI", "config.lua written", "volee is connected", timeout=30))

    written = J.read_text(j.config_file) or ""
    j.check("config.lua holds no project", box.path not in written
            and "repos = {" not in written, written[-200:])
    settings = json.loads(J.read_text(os.path.join(j.config_dir, "settings.json")) or "{}")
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


if __name__ == "__main__":
    J.main("first-run", run, sandbox="beta", description=__doc__)
