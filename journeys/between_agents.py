"""What agents write to one another is read in the second tab of Messages (`3`, then right).

Two haiku sessions in windows of their own: the first sends a message to the second, whose
transcript has it, then one to a session that does not exist. A mission is launched too: its
worker ends, and volee reports it to the coordinator. The tab shows a line for each, the
mission in a thread of its own, the lost one as not delivered, the report as volee's; Enter
opens the whole text; `volee ls` never carries a text. What was sent is read from the
transcripts, never from what an agent says of it.

    python3 journeys/between_agents.py
"""
import journey as J
from common import launch, listed_session, new_mission

SECOND = "SECOND-LINE-OF-THE-MESSAGE"


def ask(agent, to, words):
    agent.pane.type("Use the SendMessage tool once, with to = \"{}\" and exactly this message, on two "
                    "lines: \"{}\" then \"{}\". Then reply ok.".format(to, words, SECOND))
    agent.pane.keys("Enter")


def sent(agent, words):
    """The SendMessage call of `agent` that carries `words`, once it has an answer."""
    return next((c for c in agent.tool_calls("SendMessage")
                 if words in str(c["input"].get("message")) and c["result"] is not None), None)


def line(ui, words):
    """The line of the tab that has `words`."""
    return next((row for row in ui.screen().splitlines() if words in row), "")


def run(j):
    sandbox = j.sandbox.path
    j.config("agents = { poll_interval = 2 },")
    j.require("the journey's daemon starts", j.start_daemon())
    writer = j.agent("writer", mode="acceptEdits",
                     extra=("--allowedTools", "SendMessage,ToolSearch,ListAgents"))
    reader = j.agent("reader")
    ui = j.interface(cols=190, rows=50)
    j.require("volee lists them", ui.sees(writer.name[:18], reader.name[:18], timeout=60))

    ask(writer, reader.name, "HELLO-READER")
    first = j.wait(lambda: sent(writer, "HELLO-READER"), 120, 1)
    j.require("the first agent sent its message", first, writer.pane.screen()[-1200:])
    j.require("the second one has it in its transcript",
              j.wait(lambda: "HELLO-READER" in str(reader.transcript()), 90, 1), first)
    ask(writer, j.prefix + "-nobody", "HELLO-NOBODY")
    lost = j.wait(lambda: sent(writer, "HELLO-NOBODY"), 120, 1)
    j.require("it tried to write to a session that does not exist", lost, writer.pane.screen()[-1200:])
    print("what Claude Code answered: {}".format(str(lost)[:600]))

    ui.keys("3")
    j.check("For you opens first", ui.sees("[For you]"), ui.screen()[:600])
    j.check("no message of an agent is there", "HELLO-" not in ui.screen())
    ui.keys("Right")
    j.require("the second tab opens", ui.sees("[Between agents]"), ui.screen()[:600])
    j.require("the message is there", ui.sees("HELLO-READER", timeout=20), ui.screen())
    ui.show("between agents")
    row = line(ui, "HELLO-READER")
    j.check("its line says who wrote to whom, on one line",
            writer.name in row and reader.name in row and SECOND not in ui.screen(), row)
    j.check("and does not call it lost", "not delivered" not in row, row)
    row = line(ui, "HELLO-NOBODY")
    j.check("the message to nobody says not delivered", "not delivered" in row, row)
    j.check("both are outside a mission", "outside a mission" in ui.screen())
    ui.keys("g")
    if "▸" not in line(ui, "HELLO-READER"):
        ui.keys("Down")
    ui.keys("Enter")
    j.check("Enter opens the whole text", ui.sees(SECOND), ui.screen())
    ui.show("the whole message")
    ui.keys("Escape")
    j.check("esc closes it", j.wait(lambda: SECOND not in ui.screen(), 5))
    j.check("`volee ls --json` carries no text", "HELLO-" not in j.volee("ls", "--json").stdout)

    # ---- a mission: volee's own report, in its thread -----------------------------------------
    mission, worker = j.prefix + "-m", j.prefix + "-mw"
    goal = ("Launch exactly one worker named {} in the repository {} with this task: reply with the "
            "single word ok, use no tool. Then end your turn.").format(worker, sandbox)
    ui.keys("1")
    new_mission(j, ui, mission, goal, sandbox, under_steps=0)
    launch(j, ui, mission)
    found = j.wait(lambda: listed_session(j, worker), 240, 2)
    j.require("the coordinator launched its worker", found)
    if found["sessionId"] not in j.ids:
        j.ids.append(found["sessionId"])
        j._write_allowed()
    ui.keys("3", "Right")
    j.check("the report of volee arrives in the open tab, by itself",
            j.wait(lambda: "volee · " in ui.screen(), 240, 2), ui.screen())
    ui.show("with the mission")
    rows = ui.screen().splitlines()
    threads = [i for i, r in enumerate(rows) if "┃ " + mission in r]
    outside = [i for i, r in enumerate(rows) if "┃ outside a mission" in r]
    j.check("the mission has its thread, before what is outside a mission",
            threads and outside and threads[0] < outside[0], ui.screen())
    row = line(ui, "volee · ")
    j.check("the report goes from the worker to the coordinator",
            worker in row and mission in row.split("→")[-1], row)


if __name__ == "__main__":
    J.main("between-agents", run, sandbox="gamma", description=__doc__)
