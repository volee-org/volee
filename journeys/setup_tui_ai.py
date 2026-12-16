"""The guided start with an AI, from the screens: choose Claude Code, volee follows it.

Colors, choices and the write are the ones of `setup_screens`. Here the person goes on to
the AI step and presses Enter: a haiku session opens in a tab of the multiplexer (here
tmux) with a prompt that carries what volee found, no editing tool and manual permission
mode. The session hands over its whole list with one `volee propose` command; volee shows it on
its own screen, one line per project, and one Enter validates it. Nothing is listed before. Nothing is written outside the
journey, and the person's account settings never change. Proved by the transcript, the
process arguments, the disk and the panes, never by what the session says.

    python3 journeys/setup_tui_ai.py
"""
import hashlib
import json
import os
import time

import journey as J
from common import processes


def digest(path):
    try:
        with open(path, "rb") as file:
            return hashlib.sha256(file.read()).hexdigest()
    except OSError:
        return None


def setup_process():
    found = [p for p in processes("--name volee setup")
             if "/claude " in p and "--append-system-prompt-file" in p]
    return (int(found[0].split()[0]), found[0]) if found else (None, None)


def run(j):
    sandbox = j.sandbox.path
    account = os.path.join(j.home, ".claude", "settings.json")
    j.env["CLAUDE_CONFIG_DIR"] = os.path.join(j.home, ".claude")
    j._write_wrapper()
    real = digest(J.ACCOUNT_SETTINGS)
    repos_file = os.path.join(j.config_dir, "repos.json")
    j.require("the journey's daemon starts", j.start_daemon())
    os.remove(j.config_file)

    ui = j.interface(cwd=sandbox, cols=200, rows=40)
    j.require("the setup opens by itself", ui.sees("welcome to volee", timeout=30))
    ui.show("1 found")
    time.sleep(2)  # keys are ignored while the machine is looked at
    ui.keys("Enter")
    j.require("colors", ui.sees("the colors of volee"))
    ui.keys("Enter")
    j.require("choices", ui.sees("your choices"))
    ui.show("3 choices")
    ui.keys("Enter")
    ui.sees("Write 2 changes?")
    ui.keys("y")
    j.require("the AI step", ui.sees("choose your AI", "Claude Code", timeout=30))
    ui.show("4 your AI")
    j.config()
    j.check("nothing about the projects is written yet", not os.path.exists(repos_file))
    ui.keys("Enter")
    j.require("volee says the session started and follows it",
              ui.sees("your AI is working", 'a new tmux tab, "volee setup"', timeout=60))
    ui.show("following the session")
    found = j.wait(lambda: setup_process()[0], 60)
    j.require("a claude process runs under the name `volee setup`", found)
    pid, line = setup_process()
    j.check("manual permission mode, no editing tools, haiku",
            "--permission-mode manual" in line
            and "--disallowedTools=Edit,Write,NotebookEdit" in line
            and "--model haiku" in line, line[:300])
    window = next((pane for name, pane in j.windows() if name == "volee setup"), None)
    j.require("it opened in a tmux window of the journey", window)

    def listed():
        done = j.run([j.claude_program, "agents", "--json", "--all"], env=j.person)
        try:
            return next((s for s in json.loads(done.stdout or "[]") if s.get("pid") == pid), None)
        except json.JSONDecodeError:
            return None
    entry = j.wait(listed, 60, 1)
    j.require("Claude Code lists it", entry)
    j.ids.append(entry["sessionId"])
    j._write_allowed()
    agent = J.Agent(j, "volee setup", entry["sessionId"], window)

    proposal_file = os.path.join(j.state_dir, "setup-proposal.json")
    asked = []  # What a person would have been asked while it inventoried.

    def proposals():
        return [c for c in agent.tool_calls("Bash")
                if " propose" in c["input"].get("command", "") and c["result"]]

    def proposed():
        """The proposal that is only the sandbox: what a person asked for."""
        return next((c for c in reversed(proposals())
                     if sandbox in c["input"]["command"]
                     and c["input"]["command"].count("--project") == 1), None)

    told = []

    def answer():
        screen = window.screen()
        if "Do you want to proceed" in screen or "enter to select" in screen:
            if "Do you want to proceed" in screen:
                asked.append(screen[-300:])
                window.keys("Escape")
            else:
                window.keys("Enter")
            if not told:
                told.append(1)
                window.type("Only look inside {} and hand over the list: that project only. "
                            "Ask nothing more.".format(os.path.dirname(sandbox)))
                window.keys("Enter")
        elif agent.resting() and proposals() and not proposed() and len(told) < 3:
            told.append(1)
            window.type("Too much. Run volee propose again with ONE --project only: {} . "
                        "Nothing else.".format(sandbox))
            window.keys("Enter")
        elif agent.resting() and not told:
            told.append(1)
            window.type("The project that matters is {}. Hand over the list with it, now."
                        .format(sandbox))
            window.keys("Enter")
        return proposed()
    call = j.wait(answer, 300, 3)
    j.require("the session hands over its list with volee propose", call)
    command = call["input"]["command"]
    j.check("it is one command with --project and the sandbox",
            "--project" in command and sandbox in command, command[:300])
    j.check("the permission questions while it inventoried: none, or at most one",
            len(asked) <= 1, "{} question(s): {}".format(len(asked), " // ".join(" ".join(a.split())[:160] for a in asked)))
    j.check("the list is kept for volee, nothing is listed yet",
            j.wait(lambda: os.path.exists(proposal_file), 30)
            and not os.path.exists(repos_file))
    ui.keys("Enter")
    j.require("volee shows the whole list on its own screen, one line per project",
              ui.sees("your projects", "beta", timeout=30))
    ui.show("the proposal")
    j.check("the project is ticked", any("[x]" in line and "beta" in line
                                         for line in ui.screen().splitlines()), ui.screen()[-500:])
    j.check("still nothing is written before the Enter", not os.path.exists(repos_file))
    time.sleep(3)  # The screen reads the machine again before it takes keys.
    ui.keys("Enter")
    j.require("one Enter validates", ui.sees("PROJECTS VOLEE KNOWS", timeout=30))
    ui.show("the result")
    j.check("repos.json names the sandbox",
            sandbox in (J.read_text(repos_file) or ""), J.read_text(repos_file))
    j.check("the person's own ~/.claude/settings.json did not change",
            digest(J.ACCOUNT_SETTINGS) == real)
    j.check("no settings file was written in the sandbox",
            J.read_text(j.sandbox.hooks_file) == j.sandbox.hooks_before)


if __name__ == "__main__":
    J.main("setup-tui-ai", run, sandbox="beta", description=__doc__)
