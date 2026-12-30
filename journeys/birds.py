"""The birds (`b`): two real agents in the tree, what they do shown as it happens, then the film.

Two haiku sessions, one of them in a worktree of its own. In the tree, both have a bird; a commit is
made, a message goes from one to the other and is read in the bubble, then whole with `m`; a request
turns the badge on, `n` opens it over the tree, a digit then Enter answers it; Enter opens the conversation and `ctrl+q`
gives the tree back. `esc` closes it, and volee writes nothing more. volee is closed and opened: the
film of the time since then is empty, the one of the last hour stops on the commit, the message
and the request, and Enter opens the message. What the agents did is read from their transcripts.

Then a mission: volee launches it, its coordinator and its worker come to a bough of their own. The
person gives it another name, then closes it, while the birds are open. The bough has the new name and
stays on its side, and the mission is closed under that name. Its last words are in the bubble, its birds
leave, the two others stay. The tree volee keeps has a cut where the bough was, before volee ends: a
terminal that closes leaves it no time to write.

    python3 journeys/birds.py
"""
import os
import threading

import common as C
import journey as J
import livekit as K
import nomux as N
from animations import written
from common import listed, rest_for_good, say_done, state

SECOND = "SECOND-LINE-OF-THE-MESSAGE"
GOODBYE = "GOODBYE-FROM-THE-NEST"
COLS = 150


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


def tree(ui):
    """The screen without its last line, which names the chosen bird and what happens."""
    return "\n".join(ui.screen().rstrip().split("\n")[:-1])


def side(ui, name, *others):
    """The side of the trunk, which is in the middle, where `name` is written: -1, 1, or None."""
    for line in tree(ui).split("\n"):
        for other in others:
            line = line.replace(other, " " * len(other))
        at = line.find(name)
        if at >= 0:
            return 1 if at + len(name) / 2 > COLS / 2 else -1
    return None


def kept(j):
    """The tree volee keeps, line by line."""
    try:
        with open(os.path.join(j.state_dir, "tree"), encoding="utf-8") as file:
            return file.read().splitlines()
    except FileNotFoundError:
        return []


def what_is_left(j):
    """What the tree volee keeps says of the mission, by the name it was opened with."""
    return [line.split()[0] for line in kept(j) if '"{}-m"'.format(j.prefix) in line]


def a_mission_leaves(j, ui, others):
    """A mission volee made is given another name, then closed, while the birds are open."""
    mission, worker, new = j.prefix + "-m", j.prefix + "-mw", j.prefix + "-new"
    objective = ("Never release a worker. Launch exactly one worker named {} in the repository {} with this "
                 "task: reply with the single word ready, and do nothing else. Nothing else.").format(
                     worker, j.sandbox.path)
    made = j.volee("launch", "mission", mission, objective, "--repo", j.sandbox.path, "--model", "haiku",
                   "--effort", "low", "--worker-model", "haiku", "--worker-effort", "low")
    j.require("the person launches a mission", made.returncode == 0, made.stdout + made.stderr)

    def agents():
        found = listed(j)
        return found if mission in found and worker in found else None
    found = j.wait(agents, 240, 2)
    j.require("volee lists its coordinator and its worker", found, sorted(listed(j)))
    for name in (mission, worker):
        j.ids.append(found[name]["session_id"])
    j._write_allowed()
    j.require("both have a bird with its name", j.wait(
        lambda: worker in tree(ui) and mission in tree(ui).replace(worker, ""), 30), ui.screen())
    ui.show("a mission in the tree")
    rest_for_good(j, "the mission rests for good, its coordinator told of its worker",
                  [mission, worker], [worker])
    # An action with no result keeps the mission open.
    say_done(j, mission)
    j.require("its coordinator does not work", j.wait(
        lambda: state(listed(j).get(mission)) != "working", 120, 2), listed(j).get(mission))
    j.require("the birds are open", " BIRDS " in ui.screen(), ui.screen())

    # ---- another name, which only the person gives ---------------------------------------------
    was = side(ui, mission, worker)
    j.require("its bough is on one side", was, ui.screen())
    done = j.volee("mission", "rename", mission, new)
    j.require("the person gives it another name", done.returncode == 0, done.stdout + done.stderr)
    j.require("the tree has the new name, and no more the first one", j.wait(
        lambda: side(ui, new) and not side(ui, mission, worker), 20, 0.5), ui.screen())
    j.check("on the same side", side(ui, new) == was, ui.screen())
    ui.show("another name")

    closed = []
    closing = threading.Thread(target=lambda: closed.append(
        j.volee("mission", "close", mission, "--summary", GOODBYE)))
    closing.start()
    # Both are there for a few seconds: they are looked for while the command still runs.
    said = set()

    def look():
        screen = ui.screen()
        said.update(words for words in (GOODBYE, new + " is closed") if words in screen)
        return len(said) == 2
    j.wait(look, 120, 0.2)
    ui.show("its last words")
    closing.join()
    j.require("the mission is closed", closed and closed[0].returncode == 0,
              closed and (closed[0].stdout + closed[0].stderr)[:900])
    j.check("it is closed under its new name", new + " is closed" in said, ui.screen())
    j.check("its last words are in the bubble", GOODBYE in said, ui.screen())
    # What it left is said once, in a window that names it (ADR 0082): the person closes it.
    # It is not said at every close: only when an agent of the mission is still put away with
    # it at that moment, which depends on when git answered.
    told = ui.sees(new + " is closed", "Nothing is lost", timeout=15)
    if told:
        ui.keys("Escape")
    j.check("the window that says what the mission left, when it is said, closes with Escape",
            not told or ui.lacks("Nothing is lost", timeout=10), ui.screen())
    j.check("its birds left, and their names with them", j.wait(
        lambda: new not in tree(ui) and mission not in tree(ui), 40), ui.screen())
    j.check("the others are still there", all(name in tree(ui) for name in others), ui.screen())
    ui.show("after the mission")
    j.check("the tree volee keeps has a cut where its bough was, while volee runs",
            j.wait(lambda: what_is_left(j) == ["cut"], 20), "\n".join(kept(j)))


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
    ui = j.interface(cols=COLS, rows=44)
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
    ui = j.interface(cols=COLS, rows=44)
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

    # ---- a mission is closed -------------------------------------------------------------------
    a_mission_leaves(j, ui, [writer.name, reader.name])
    ui.keys("Escape")
    j.check("q quits", C.quits(ui))
    j.check("and still has it once volee is closed", what_is_left(j) == ["cut"], "\n".join(kept(j)))


if __name__ == "__main__":
    J.main("birds", run, sandbox="gamma", description=__doc__)
