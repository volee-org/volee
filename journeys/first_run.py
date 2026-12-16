"""First run: an empty home, and the setup that proposes what to write.

The setup opens by itself, says what it found on the machine, proposes a config.lua and
the hooks of the repository a session runs in, and writes them only after Enter then y.
No model is asked anything: one idle haiku session is there to be found.

    python3 journeys/first_run.py
"""
import glob
import json
import os

import journey as J


def run(j):
    box = j.sandbox
    others = [path for path in glob.glob(os.path.join(J.SANDBOXES, "*"))
              if os.path.realpath(path) != box.path]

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
        j.check("nothing is written " + when, not config and not hooks,
                "config.lua {} · hooks {}".format("written" if config else "absent",
                                                 "changed" if hooks else "unchanged"))

    # `project` only: the session never reads the hooks the setup writes.
    agent = j.agent("seen", hooks=False, sources="project")
    ui = j.interface(cwd=box.path)
    j.require("the setup opens by itself on an empty home",
              ui.sees("welcome to volee · what it found", timeout=30))
    j.require("it finds the session that is open", ui.sees(agent.name, timeout=30))

    lines = ui.screen().splitlines()
    session = next((line for line in lines if agent.name in line), "")
    repository = next((line for line in lines if "a session runs there" in line), "")
    j.check("it says which Claude Code and multiplexer it found",
            any("✓ Claude Code" in line for line in lines)
            and any("tmux (volee runs in it)" in line for line in lines))
    j.check("the session has no hooks yet", "beta" in session and " no " in session,
            session.strip(" ┃"))
    j.check("its repository is listed, seen because a session runs there",
            "beta" in repository, repository.strip(" ┃"))
    nothing_written("while the machine is shown")

    ui.keys("Enter")
    j.require("Enter offers the colors, with a preview", ui.sees("the colors of volee"))
    ui.keys("Enter")
    j.require("Enter keeps them and shows what volee would write",
              ui.sees("what volee would write", j.config_file))
    lines = ui.screen().splitlines()
    config = next((line for line in lines if j.config_file in line), "")
    hooks = next((line for line in lines if "] beta " in line), "")
    j.check("a new config.lua is ticked", "[x]" in config and "new file" in config,
            config.strip(" ┃"))
    j.check("the session's repository is one ticked line: listed and hooked",
            "[x]" in hooks and "config.lua + hooks" in hooks, hooks.strip(" ┃"))
    # The file of its hooks is said under the line the arrows are on.
    for _ in range(6):
        if any("▸" in line and "] beta " in line for line in ui.screen().splitlines()):
            break
        ui.keys("Down", pause=0.2)
    j.check("its hooks file is said to be ignored by git",
            ui.sees("/beta/.claude/settings.local.json", "ignored ✓"), ui.screen()[-700:])
    lines = ui.screen().splitlines()
    # Two lines and no more: `y` would otherwise write in a repository the journey
    # does not put back.
    ticked = [line.strip(" ┃") for line in lines if "[x]" in line]
    j.require("nothing else is ticked",
              len(ticked) == 2 and all(j.config_file in line or "beta" in line
                                       for line in ticked), ticked)
    nothing_written("with the proposal on screen")

    ui.keys("Enter")
    j.require("Enter asks before writing", ui.sees("Write 2 files?"))
    nothing_written("while the question waits")
    ui.keys("n")
    j.check("another key than y takes the question away", ui.lacks("Write 2 files?"))
    nothing_written("after that key")

    ui.keys("Enter")
    j.require("the question comes back", ui.sees("Write 2 files?"))
    ui.keys("y")
    j.require("y writes and says so", ui.sees("✓ wrote", "✓ hooks in beta", timeout=30))

    written = J.read_text(j.config_file) or ""
    j.check("config.lua lists the repository", box.path in written)
    checked = j.volee("config", "check")
    j.check("`volee config check` accepts it",
            checked.returncode == 0 and "is valid" in checked.stdout,
            (checked.stdout + checked.stderr).strip()[:200])
    token = (J.read_text(os.path.join(j.state_dir, "hook-token")) or "").strip()
    try:
        entry = json.loads(J.read_text(box.hooks_file))["hooks"]["PermissionRequest"][0]["hooks"][0]
    except (TypeError, KeyError, IndexError, json.JSONDecodeError):
        entry = {}
    command = str(entry.get("command", ""))
    j.check("the repository's hooks are volee commands for this home, and hold no token",
            command.startswith("VOLEE_HOOK=1 ") and command.endswith(" hook PermissionRequest")
            and j.state_dir in command and token not in (J.read_text(box.hooks_file) or ""),
            command)
    reached = [path for path in others
               if "VOLEE_HOOK=1" in (J.read_text(
                   os.path.join(path, ".claude", "settings.local.json")) or "")]
    j.check("no other repository got hooks", not reached, reached or "")

    ui.keys("Enter")
    j.check("Enter closes the setup on the sessions",
            ui.lacks("what volee would write") and ui.sees(agent.name, "daemon ok"))
    ui.keys("q")
    j.require("q quits", ui.sees("volee-ended 0"))

    again = j.interface(cwd=box.path)
    j.require("volee opens again", again.sees(agent.name, "daemon ok", timeout=30))
    j.check("the setup does not open by itself a second time",
            "welcome to volee" not in (again.still(quiet=2) or again.screen()))


if __name__ == "__main__":
    J.main("first-run", run, sandbox="beta", description=__doc__)
