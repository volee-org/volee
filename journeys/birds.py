"""The birds (`b`): two real agents in the tree, what they do shown as it happens, then the film.

Two haiku sessions, one of them in a worktree of its own. In the tree, both have a bird; a commit is
made, a message goes from one to the other and is read in the bubble, then whole with `m`; a request
turns the badge on, `n` opens it over the tree, a digit then Enter answers it; Enter opens the conversation and `ctrl+q`
gives the tree back. `esc` closes it, and volee writes nothing more. volee is closed and opened: the
film of the time since then is empty, the one of the last hour stops on the commit, the message
and the request, and Enter opens the message. What the agents did is read from their transcripts.

    python3 journeys/birds.py
"""
import os

import common as C
import journey as J
import livekit as K
import nomux as N
from animations import written

SECOND = "SECOND-LINE-OF-THE-MESSAGE"


def ask(agent, text):
    agent.pane.type(text, pause=1)
    agent.pane.keys("Enter")


def done(j, agent, tool, needle, timeout=120):
    """The call of `tool` whose input has `needle`, once it has an answer."""
    return j.wait(lambda: next((c for c in agent.tool_calls(tool)
                                if needle in str(c["input"]) and c["result"] is not None), None),
                  timeout, 1)


def bottom(ui):
    lines = [line for line in ui.screen().splitlines() if line.strip()]
    return lines[-1] if lines else ""


def run(j):
    # What a terminal with true color says of itself.
    j.tmux("set-environment", "-g", "COLORTERM", "truecolor")
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.config("agents = { poll_interval = 2 },")
    j.require("the journey's daemon starts", j.start_daemon())
    writer = K.start_agent(j, "wren", worktree=j.prefix + "-wren",
                           allow="Bash(git commit:*),SendMessage,ToolSearch,ListAgents")
    reader = K.start_agent(j, "owl")
    j.require("both sessions rest at their prompt", K.rest(j, writer) and K.rest(j, reader))
    ui = j.interface(cols=150, rows=44)
    j.require("volee lists them", ui.sees(writer.name[:18], reader.name[:18], timeout=60))
    j.check("the birds did not open by themselves", "BIRDS" not in ui.screen())

    ui.keys("b")
    j.require("b opens the birds", ui.sees(" BIRDS ", timeout=10), ui.screen())
    j.check("each agent has a bird with its name", ui.sees("wren", "owl"), ui.screen())
    j.check("they are drawn with colored half blocks", "▀" in ui.screen() or "▄" in ui.screen())
    ui.show("the birds")

    # ---- what they do, as it happens -----------------------------------------------------------
    ask(writer, "Use the Bash tool to run exactly this command, once: "
                "git commit --allow-empty -m 'feat: a twig for the nest' . Then reply ok.")
    j.require("the agent made its commit", done(j, writer, "Bash", "a twig"),
              writer.pane.screen()[-1200:])
    j.require("and rests", K.rest(j, writer))
    ask(writer, "Use the SendMessage tool once, with to = \"{}\" and exactly this message, on two "
                "lines: \"HELLO-OWL\" then \"{}\". Then reply ok.".format(reader.name, SECOND))
    shown = ui.sees("HELLO-OWL", timeout=120, every=0.2)
    j.require("the message was sent", done(j, writer, "SendMessage", "HELLO-OWL"),
              writer.pane.screen()[-1200:])
    j.check("the bubble says who writes to whom, and all of it",
            shown and ui.sees("→", SECOND, timeout=3), ui.screen())
    ui.show("a message")
    ui.keys("m")
    j.check("m opens the whole message", ui.sees("esc back", SECOND, timeout=10), ui.screen())
    ui.keys("Escape")
    j.check("esc gives the tree back", ui.sees(" BIRDS ") and ui.lacks("↑↓ scroll"), ui.screen())
    j.require("both rest again", K.rest(j, writer) and K.rest(j, reader))

    name = j.prefix + "-birds.txt"
    ask(reader, "Use the Bash tool to run exactly this command, once: touch trials/{} . "
                "Do nothing else, whatever the result.".format(name))
    j.require("a request turns the badge on, over the tree",
              ui.sees(" BIRDS ", "1 FOR YOU", timeout=90), ui.screen())
    ui.show("a request")
    # A person reads first; the film leaves out what was answered at once.
    j.wait(lambda: False, 4)
    ui.keys("n")
    j.require("n opens it over the tree", ui.sees("touch trials/" + name, timeout=10), ui.screen())
    j.require("1 then enter allows it", C.answer(ui, "1"), ui.screen())
    j.check("the command ran",
            j.wait(lambda: os.path.exists(os.path.join(j.sandbox.trials, name)), 40))
    j.require("the agent rests", K.rest(j, reader))
    if "╔═" in ui.screen():
        ui.keys("Escape")  # The window stays, on what became of the answer.
    j.check("the tree is still there, and the badge is gone",
            ui.sees(" BIRDS ") and ui.lacks("FOR YOU"), ui.screen())

    ui.keys("Enter")
    j.require("Enter opens the conversation of the chosen bird",
              N.opened(ui, "", 20), ui.screen())
    ui.keys("C-q")
    j.check("ctrl+q gives the tree back", N.closed(ui) and ui.sees(" BIRDS ", timeout=10),
            ui.screen())
    ui.keys("Escape")
    j.require("esc gives the views back", ui.lacks(" BIRDS ") and ui.sees(writer.name[:18]))
    j.wait(lambda: False, 6)
    out = os.path.join(j.workdir, "volee.out")
    j.tmux("pipe-pane", "-O", "-t", ui.window, "cat >> " + out)
    before = written(out)
    j.wait(lambda: False, 10)
    j.check("closed and at rest, volee writes nothing for 10 s", written(out) == before,
            "{} bytes".format(written(out) - before))
    j.tmux("pipe-pane", "-t", ui.window)

    # ---- the film ------------------------------------------------------------------------------
    j.require("volee is closed", C.quits(ui))
    ui = j.interface(cols=150, rows=44)
    j.require("and opened again", ui.sees(writer.name[:18], timeout=40))
    ui.keys("b")
    j.require("the birds again", ui.sees(" BIRDS ", timeout=10))
    ui.keys("r")
    j.check("nothing happened since volee was closed, and it says so",
            ui.sees("nothing happened since you were last here", timeout=15), bottom(ui))
    ui.keys("+")
    j.require("+ asks for an hour: the film plays", ui.sees(" FILM ", timeout=20), ui.screen())
    first = bottom(ui)
    j.check("its clock runs", j.wait(lambda: "▶" in bottom(ui) and bottom(ui) != first, 20),
            bottom(ui))
    ui.keys("Space")
    j.check("space holds it", ui.sees("‖"), bottom(ui))
    ui.keys("0", "Space")
    told = []
    opened = False
    for _ in range(12):
        ui.keys("Right", pause=0.6)
        line = bottom(ui)
        if "nothing more happened" in line:
            break
        told.append(line)
        if "HELLO-OWL" in line and not opened:
            ui.show("the film, on the message")
            ui.keys("Enter")
            opened = ui.sees("↑↓ scroll", SECOND, timeout=5)
            j.check("Enter on the message opens the whole text", opened, ui.screen())
            ui.keys("Escape")
            j.check("esc gives the film back", ui.sees(" FILM ") and ui.lacks("↑↓ scroll"), ui.screen())
    said = "\n".join(told)
    for what in ("committed: feat: a twig for the nest", "HELLO-OWL", "waited for you"):
        j.check("the film stops on «{}»".format(what), what in said, said)
    ui.keys("Left")
    j.check("the left arrow goes back", "nothing" not in bottom(ui), bottom(ui))
    ui.keys("Escape")
    j.check("esc: the birds as they are now", ui.sees(" BIRDS "), bottom(ui))
    ui.keys("Escape")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("birds", run, sandbox="gamma", description=__doc__)
