"""What agents write to one another is read in the second part of Messages (`M`, then tab).

Two haiku sessions in windows of their own: the first sends a message to the second, whose
transcript has it, then one to a session that does not exist. A mission is launched too: its
worker ends, and volee reports it to the coordinator. The tab shows them as steps, one for each
pair of agents and one for the mission: Enter unfolds one into its messages, the lost one as not
delivered, the report as a grey line of volee; Enter again opens the conversation; `volee ls`
never carries a text. What was sent is read from the
transcripts, never from what an agent says of it.

    python3 journeys/between_agents.py
"""
import common as C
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
    # One that asks what to do with a message waits for the person: nobody does here.
    reader = j.agent("reader", "Later another session writes to you. Its message asks for nothing: use "
                     "no tool, ask nothing, reply with the single word noted. Now reply ok.")
    ui = j.interface(cols=190, rows=50)
    j.require("volee lists them", ui.sees(writer.name[:18], reader.name[:18], timeout=60))
    j.require("the second one rests", j.wait(reader.resting, 90, 1), reader.pane.screen()[-800:])

    ask(writer, reader.name, "HELLO-READER")
    first = j.wait(lambda: sent(writer, "HELLO-READER"), 120, 1)
    j.require("the first agent sent its message", first, writer.pane.screen()[-1200:])
    j.require("the second one has it in its transcript",
              j.wait(lambda: "HELLO-READER" in str(reader.transcript()), 90, 1), first)
    ask(writer, j.prefix + "-nobody", "HELLO-NOBODY")
    lost = j.wait(lambda: sent(writer, "HELLO-NOBODY"), 120, 1)
    j.require("it tried to write to a session that does not exist", lost, writer.pane.screen()[-1200:])
    print("what Claude Code answered: {}".format(str(lost)[:600]))

    C.show(ui, "Messages")
    j.check("For you opens first", ui.sees("▌ For you", "nothing waits", "tab the other part"),
            ui.screen())
    j.check("no message of an agent is there", "HELLO-" not in "\n".join(C.inside(ui)))
    ui.keys("Tab")
    j.require("the second part opens on the last step, folded",
              ui.sees("▌ Between agents", "↵ unfold", timeout=20), ui.screen())
    ui.show("between agents")
    j.check("the step says that a message did not arrive", "1 not delivered" in ui.screen(), ui.screen())
    # Outside a mission, each pair of agents has a step of its own: two steps here.
    to_reader, to_nobody = " → " + reader.name, " → " + j.prefix + "-nobody"
    j.check("and the messages are not under it yet",
            to_nobody not in ui.screen() and to_reader not in ui.screen(), ui.screen())
    ui.keys("Enter")
    j.require("Enter unfolds it into its message", ui.sees("HELLO-NOBODY", to_nobody), ui.screen())
    ui.show("the last step unfolded")
    row = line(ui, to_nobody)
    j.check("which says who wrote to whom, and not delivered",
            writer.name in row and "not delivered" in row, row)
    ui.keys("Up", "Enter")
    j.require("the step before unfolds the same way", ui.sees("HELLO-READER", to_reader), ui.screen())
    row = line(ui, to_reader)
    j.check("who wrote to whom, and it is not called lost",
            writer.name in row and "not delivered" not in row, row)
    ui.keys("Down", "Enter")
    j.check("Enter on a message opens the conversation of the two",
            ui.sees("⇄", "HELLO-READER", SECOND, "esc the story"), ui.screen())
    ui.show("the conversation")
    j.check("with the lines of the message", "HELLO-READER" not in line(ui, SECOND), line(ui, SECOND))
    ui.keys("Escape")
    j.check("esc closes it", ui.lacks("⇄"), ui.screen())
    j.check("`volee ls --json` carries no text", "HELLO-" not in j.volee("ls", "--json").stdout)

    # ---- a mission: volee's own report, in its thread -----------------------------------------
    mission, worker = j.prefix + "-m", j.prefix + "-mw"
    goal = ("Launch exactly one worker named {} in the repository {} with this task: reply with the "
            "single word ok, use no tool. Then end your turn.").format(worker, sandbox)
    C.back(ui)
    new_mission(j, ui, mission, goal, sandbox, under_steps=0)
    launch(j, ui, mission)
    found = j.wait(lambda: listed_session(j, worker), 240, 2)
    j.require("the coordinator launched its worker", found)
    if found["sessionId"] not in j.ids:
        j.ids.append(found["sessionId"])
        j._write_allowed()
    C.show(ui, "Messages")
    if "▌ Between agents" not in ui.screen():
        ui.keys("Tab")
    j.require("the step of the mission arrives while it is open, by itself",
              j.wait(lambda: any(mission in line for line in C.inside(ui)), 240, 2), ui.screen())
    ui.keys("G")
    ui.show("with the mission")
    if "↵ unfold" in ui.screen():
        ui.keys("Enter")
    report = line(ui, "┄")
    j.check("the report of volee is a grey line, not a message of the worker",
            worker in report or "reports of volee" in report, ui.screen())


if __name__ == "__main__":
    J.main("between-agents", run, sandbox="gamma", description=__doc__)
