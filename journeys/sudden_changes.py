"""What changes by itself under the fingers: the rest of a sentence commands nothing, and
no text nor its start is lost.

Real haiku sessions, volee at the keyboard in a private tmux, each case made to happen while
keys are being typed:

- the key the person set for the requests (`view.requests`, here `alt+n`) closes them over a
  conversation in INSERT: what follows in the same burst is the agent's, all of it;
- two reasons for a denial are written while the daemon does not answer (it is stopped with
  SIGSTOP, then goes on): each is there again on its own request, and nothing else is asked;
- the terminal of the agent in the live view is closed in the middle of a sentence: `esc`
  closes the view, and the letters after it change no view and do not quit;
- in the rail of a narrow screen, the selected session ends: an Enter pressed at once does
  not choose the one that came in its place;
- an agent opens by itself: an `i` and a ctrl+c pressed at once do not interrupt its first turn,
  and a ctrl+c pressed later, in INSERT, does.

Proved by the agents' own screens and transcripts, and by the screen of volee.

    python3 journeys/sudden_changes.py
"""
import json
import os
import signal
import time

import common as C
import journey as J
import ours
import livekit as K
import nomux as N
from live_view import prompt_line

COMMAND = ("Use the Bash tool to run exactly this command, once: touch trials/{} . "
           "Do nothing else, whatever the result.")
STORY = ("Write a story of sixty short numbered sentences about a lighthouse, all of it in "
         "your answer. Use no tool.")
WAIT = ("Use the Bash tool to run exactly this command, once, in the foreground: "
        "python3 -c 'import time; time.sleep(50)' # sleep 50")


def run(j):
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.config("view = { requests = \"alt+n\" },\n")
    j.require("the journey's daemon starts", j.start_daemon())
    talk, one, two = (K.start_agent(j, label) for label in ("talk", "one", "two"))
    j.require("the sessions rest at their prompt", all(K.rest(j, a) for a in (talk, one, two)))
    ui = j.interface()
    K.tmux_window_size(j, ui, 100, 30)
    j.require("volee lists the three", ui.sees(talk.name, one.name, two.name, timeout=40))

    def burst(*keys):
        """These keys in one write, as fast as a terminal can send them."""
        j.tmux("send-keys", "-t", ui.window, *keys)

    def pick(agent):
        K.clear_filter(ui)
        ui.keys("/")
        ui.type(agent.name)
        ui.keys("Enter")

    def until(gone, timeout=40, key=None):
        """Waits, with no pause to speak of, until `gone(screen)`, pressing `key` meanwhile."""
        end = time.time() + timeout
        while time.time() < end:
            if gone(ui.screen()):
                return True
            if key:
                burst(key)
            time.sleep(0.05)
        return False

    # ---- what follows the key that closes the requests is the agent's ---------------------
    for agent in (one, two):
        agent.pane.type(COMMAND.format(j.prefix + "-" + agent.name + ".txt"), pause=1)
        agent.pane.keys("Enter")
    j.require("the first is written to", K.talk_to(j, ui, talk))
    j.require("two requests wait, and the badge names the key that was set",
              ui.sees("● 2 FOR YOU", "alt+n opens", timeout=60), ui.screen()[-300:])
    ui.keys("M-n")
    j.require("alt+n opens them, in INSERT", ui.sees("asks you a permission", "1 Allow"), ui.screen())
    burst("M-n", "g", "o", "o", "n")
    j.check("alt+n closes them, and the whole word typed at once is in the agent's prompt",
            j.wait(lambda: (prompt_line(talk) or "").replace("❯", "").strip() == "goon", 5),
            prompt_line(talk))
    j.require("ctrl+q, twice, gives the list back", N.leave(ui, talk.name))

    # ---- two texts refused in a row ------------------------------------------------------
    texts = {one: "not in this folder", two: "ask me tomorrow"}
    j.daemon_status()
    j.require("it is held still", ours.send(j.daemon, signal.SIGSTOP))
    try:
        for agent, text in texts.items():
            C.back(ui)
            pick(agent)
            C.show(ui, "Messages")
            j.require("the request of {} is there".format(agent.name),
                      ui.sees("touch trials/{}-{}".format(j.prefix, agent.name), "1 Allow"), ui.screen())
            time.sleep(1)
            ui.keys("i", pause=0.1)
            ui.type(text, pause=0.1)
            ui.keys("Enter")
            if "Your answer:" not in ui.screen():
                ui.keys("Escape")  # volee knows already that the daemon is not there: the text stays.

        def again(text):
            """Whether a request is asked again, not answered, with this text still on it."""
            screen = ui.screen()
            return (text in screen and "asks you a permission" in screen
                    and "Your answer:" not in screen and "◷" not in screen)

        for text in texts.values():
            def found():
                if again(text):
                    return True
                ui.keys("n", pause=0.8)
                return False
            j.check("a text that was not taken is there again, on its request: " + text,
                    j.wait(found, 40, 0.2), ui.screen())
            ui.show("a text that was not taken")
        C.back(ui)
    finally:
        ours.send(j.daemon, signal.SIGCONT)
    j.require("the daemon goes on", j.wait(lambda: j.volee("ls").returncode == 0, 20))
    for agent in (one, two):
        if agent.pane.sees("Do you want", timeout=3):
            agent.pane.keys("Escape")
    j.check("no command ran", not [n for n in os.listdir(j.sandbox.trials)
                                   if n.startswith(j.prefix)])

    # ---- the view ends in the middle of a sentence ----------------------------------------
    time.sleep(3)
    for _ in texts:
        if "volee-ended" in ui.screen() or C.shape(ui):
            break
        # A window gives each text back, when its request left meanwhile.
        ui.keys("Escape", pause=1)
    C.to_tree(ui)
    j.require("the conversation opens again, to write", K.talk_to(j, ui, talk))
    burst("a", "a")
    j.tmux("kill-window", "-t", talk.pane.window)
    j.require("its terminal is closed while letters are typed",
              until(lambda s: "keys go to " + talk.name not in s, key="a"))
    ui.show("the view that ended")
    for key in ("a", "Escape", "v", "J", "q", "X", "y"):
        burst(key)
        time.sleep(0.08)
    time.sleep(0.3)
    ui.show("after esc and the rest of the sentence")
    j.check("the letters after esc commanded nothing: volee is there, on the same tree",
            C.up(ui) and C.shape(ui) == "tree" and "volee-ended" not in ui.screen(), ui.screen())
    time.sleep(1)
    ui.keys("v")
    j.check("after a pause a key is volee's again", j.wait(lambda: C.shape(ui) == "list", 10))
    C.to_tree(ui)

    # ---- the rail of a narrow screen ------------------------------------------------------
    K.clear_filter(ui)
    K.tmux_window_size(j, ui, 80, 24)
    pick(two)
    K.clear_filter(ui)
    ui.keys("Tab")
    j.require("tab opens the rail, on the session about to end",
              ui.sees("RAIL", "▸  ○ " + two.name), ui.screen())
    j.tmux("kill-window", "-t", two.pane.window)
    j.require("it leaves the list by itself", until(lambda s: two.name not in s, timeout=60))
    burst("Enter")
    time.sleep(0.2)
    ui.show("Enter at once")
    j.check("Enter chose nothing: the rail is still open, and says why",
            "RAIL" in ui.screen() and "this just changed" in ui.screen(), ui.screen())
    time.sleep(1)
    ui.keys("Enter")
    j.check("after a pause it chooses", ui.lacks("RAIL"))

    # ---- an agent that opens by itself ----------------------------------------------------
    K.tmux_window_size(j, ui, 100, 40)
    N.log_claude(j)
    name = j.prefix + "-story"
    C.new_worker(j, ui, j.sandbox.path, name, STORY)
    ui.keys("Enter", pause=0)
    j.require("it opens by itself", until(lambda s: "i writes to " + name in s, timeout=90))
    burst("i")
    burst("C-c")
    time.sleep(0.2)
    ui.show("i and ctrl+c at once")
    # The foot says why first, then the mode again; an `i` that had acted would leave INSERT there.
    j.check("volee says that it did not take them", "this just changed" in ui.screen(), ui.screen())
    j.check("neither did anything: volee is there, in NORMAL",
            until(lambda s: "just changed" not in s, timeout=15) and N.mode(ui, name) == "NORMAL",
            ui.screen())
    session = j.wait(lambda: C.listed_session(j, name), 60, 1)
    j.require("Claude Code lists it", session)
    N.adopt_id(j, session)
    agent = J.Agent(j, name, session["sessionId"], None)

    def interrupted():
        return "Request interrupted by user" in json.dumps(agent.transcript())

    j.check("its first turn goes to its end", N.resting(j, name) and not interrupted())
    j.check("with its answer", "lighthouse" in json.dumps(agent.transcript()[2:]).lower())
    j.require("i writes to it, after a pause", N.write(ui, name))
    ui.type(WAIT, pause=1)
    ui.keys("Enter")
    j.require("it runs a command that lasts",
              j.wait(lambda: any("sleep 50" in str(c["input"]) for c in agent.tool_calls("Bash")),
                     60), ui.screen())
    time.sleep(1)
    ui.keys("ctrl+c")
    j.check("a ctrl+c pressed later does interrupt it", j.wait(interrupted, 20))
    j.check("ctrl+q, twice, gives the list back", N.leave(ui, name))


if __name__ == "__main__":
    J.main("sudden-changes", run, sandbox="gamma", description=__doc__)
