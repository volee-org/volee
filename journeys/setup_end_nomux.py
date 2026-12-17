"""The end of the setup session, in volee, in a terminal that is in no multiplexer.

From the guided start, Enter on step 4 opens the setup session in volee. The person answers
it as a person does, through volee's own terminal; it hands over its list with `volee
propose` and ends. Read in its transcript, never on the screen: its last message says it is
done and its last line is the step of this path (`ctrl+q`, back to volee), with neither the
step of another path nor a request to be told when it is done. Then `ctrl+q` gives volee's
screen with the list, and one Enter writes it.

    python3 journeys/setup_end_nomux.py
"""
import os
import time

import journey as J
import nomux as N

SETUP = "volee setup"


def run(j):
    sandbox = j.sandbox.path
    j.env["CLAUDE_CONFIG_DIR"] = os.path.join(j.home, ".claude")
    j._write_wrapper()
    N.log_claude(j)
    real = J.Guard.digest_settings()
    repos_file = os.path.join(j.config_dir, "repos.json")
    j.require("the journey's daemon starts", j.start_daemon())
    os.remove(j.config_file)

    ui = N.interface(j, cwd=sandbox)
    j.require("the setup opens by itself", ui.sees("welcome to volee", timeout=30))
    N.check_no_multiplexer(j)
    time.sleep(2)
    ui.keys("Enter")
    j.require("colors", ui.sees("the colors of volee"))
    ui.keys("Enter")
    j.require("choices", ui.sees("your choices"))
    ui.keys("Enter")
    ui.sees("Write 2 changes?")
    ui.keys("y")
    j.require("the AI step", ui.sees("choose your AI", "Claude Code", timeout=30))
    before = N.session_ids(j)
    ui.keys("Enter")
    j.require("the setup session opens in volee", N.opened(ui, SETUP, 90))
    session = j.wait(lambda: N.find_session(j, SETUP, sandbox, before), 60, 1)
    j.require("Claude Code lists the setup session", session)
    N.adopt_id(j, session)
    agent = J.Agent(j, SETUP, session["sessionId"], None)
    proposal_file = os.path.join(j.state_dir, "setup-proposal.json")
    told = []

    def proposed():
        return next((c for c in reversed(agent.tool_calls("Bash"))
                     if " propose" in c["input"].get("command", "") and c["result"]
                     and not c["error"] and sandbox in c["input"]["command"]
                     and c["input"]["command"].count("--project") == 1), None)

    def answer():
        """What a person does in the session: sends away a dialog about a folder outside the
        sandbox, takes the first choice of a question, and says once which project matters."""
        screen = ui.screen()
        if "Do you want to proceed" in screen:
            ui.keys("Escape")
            told.append(1)
            ui.type("Only look inside {} and hand over the list: that project only, with volee "
                    "propose. Ask nothing more.".format(os.path.dirname(sandbox)))
            ui.keys("Enter")
        elif "enter to select" in screen:
            ui.keys("Enter")
        elif "esc to cancel" in screen:
            ui.keys("Escape")
        elif agent.resting() and not told:
            told.append(1)
            ui.type("The project that matters is {}. Hand over the list with it, now, with volee "
                    "propose, and nothing else.".format(sandbox))
            ui.keys("Enter")
        elif agent.resting() and len(told) < 3 and not proposed():
            told.append(1)
            ui.type("Run volee propose with ONE --project only: {} . Nothing else.".format(sandbox))
            ui.keys("Enter")
        return proposed()
    call = j.wait(answer, 300, 3)
    j.require("the session hands over its list with volee propose", call)
    j.check("volee kept the list, nothing is listed yet",
            j.wait(lambda: os.path.exists(proposal_file), 30) and not os.path.exists(repos_file))
    j.wait(agent.resting, 120, 2)
    text = N.check_end(j, agent, "volee")
    ui.show("the end of the setup session, in volee")
    # ---- ctrl+q: the list waits, one Enter writes it ---------------------------------------
    ui.keys(N.BACK)
    j.check("ctrl+q gives volee's screen back", N.closed(ui, SETUP))
    j.require("the list is on volee's screen", ui.sees("your projects", timeout=60))
    ui.show("the list")
    j.check("still nothing is written before the Enter", not os.path.exists(repos_file))
    time.sleep(3)
    ui.keys("Enter")
    j.require("one Enter validates", ui.sees("PROJECTS VOLEE KNOWS", timeout=30))
    ui.show("the result")
    j.check("repos.json was written by that one Enter", bool(J.read_text(repos_file)), J.read_text(repos_file))
    j.check("the person's own ~/.claude/settings.json did not change", J.Guard.digest_settings() == real)


if __name__ == "__main__":
    J.main("setup-end-nomux", run, sandbox="beta", description=__doc__)
