"""Messages, by its keys: what waits is answered with a digit, and what the agents wrote is read.

Two haiku sessions. The first asks a question: a digit answers it, `u` takes the answer back
before it left, and the agent has nothing; the digit again, and it leaves by itself three
seconds later. It then asks a permission: `2` refuses it at once. It asks another one while
the digit `3` is held down: nothing is answered by what was typed as it came. Then it writes
to the second one, and `i` in their conversation writes to it. What an agent received is read
in its transcript and in the sandbox, never in what it says.

    python3 journeys/messages_screen.py
"""
import os
import time

import journey as J

QUESTION = ("Use the AskUserQuestion tool exactly once, with one question \"Which fruit?\" (header "
            "\"Fruit\"), single choice, and exactly these two options: Apple, with the description "
            "\"It is red.\", and Banana, with the description \"It is yellow.\" Do nothing else, "
            "whatever the answer.")
TOUCH = "Use the Bash tool to run exactly: touch trials/{} . Nothing else, whatever the result."
SEND = ("Use the SendMessage tool once, with to = \"{}\", summary \"The fruit is chosen\" and exactly "
        "this message: \"The fruit is chosen. HELLO-FRUIT\". Then reply ok.")
# What the screen promises: three seconds to take an answer back.
UNDO = 3


def run(j):
    j.config("agents = { poll_interval = 2 },")
    j.require("the journey's daemon starts", j.start_daemon())
    other = j.agent("reader")
    agent = j.agent("writer", QUESTION, extra=("--allowedTools", "SendMessage,ToolSearch,ListAgents"))
    ui = j.interface(cols=190, rows=50)
    # A key typed before the interface is there is lost.
    j.require("volee lists them", ui.sees(agent.name[:18], other.name[:18], timeout=60), ui.screen())

    def call(tool, words):
        return next((c for c in agent.tool_calls(tool) if words in str(c["input"])), None)

    def result(tool, words):
        found = call(tool, words)
        return found if found and found["result"] is not None else None

    def ask(words):
        """Gives the agent its next task, once it rests."""
        j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))
        agent.pane.type(words, pause=1)
        agent.pane.keys("Enter")

    # ---- a question: the whole of it, its answers and what each does -------------------------
    ui.keys("3")
    j.require("the question is whole on the screen, with what each answer does",
              ui.card("Which fruit?", "1   Apple", "→ It is red.", "2   Banana", "→ It is yellow."),
              ui.screen())
    j.check("neither the rail nor the panel is there", "LEADS" not in ui.screen())
    ui.show("a question")
    ui.keys("2", pause=0.2)
    j.require("the answer waits, and the screen says that the agent does too",
              ui.sees("u undo", timeout=2), ui.screen())
    ui.show("answered, not sent")
    ui.keys("u")
    time.sleep(UNDO + 2)
    j.check("u takes it back: the agent has no answer, after the delay too",
            result("AskUserQuestion", "Which fruit?") is None)
    j.require("and the question is there again", ui.card("Which fruit?", "2   Banana"), ui.screen())
    ui.keys("2", pause=0)
    pressed = time.time()
    got = j.wait(lambda: result("AskUserQuestion", "Which fruit?"), 40, 0.2)
    j.check("the answer leaves by itself and the agent has it, Banana",
            got and "Banana" in got["result"] and "Apple" not in got["result"], got)
    j.check("not before its {} seconds".format(UNDO), time.time() - pressed >= UNDO - 0.2,
            "{:.1f} s".format(time.time() - pressed))

    # ---- a permission: refused at once -------------------------------------------------------
    denied, allowed = j.prefix + "-denied.txt", j.prefix + "-allowed.txt"

    def path(name):
        return os.path.join(j.sandbox.trials, name)

    ask(TOUCH.format(denied))
    j.require("a permission shows its command and the effect of each answer",
              ui.card("$ touch trials/" + denied, "1   Allow", "2   Deny", "→ Nothing runs."), ui.screen())
    ui.show("a permission")
    ui.keys("2", pause=0)
    j.check("a refusal cannot be taken back: no u", "u undo" not in ui.screen())
    got = j.wait(lambda: result("Bash", denied), 20, 0.2)
    j.check("the agent was told no, and nothing ran",
            got and got["error"] and "Denied by the user in volee" in got["result"]
            and not os.path.exists(path(denied)), got)

    # ---- typed as it arrives -------------------------------------------------------------------
    ask(TOUCH.format(allowed))
    arrived = None
    until = time.time() + 60
    while time.time() < until and not arrived:
        # `3` is this screen as long as nothing is asked, then a yes for good.
        ui.keys("3", pause=0)
        arrived = "$ touch trials/" + allowed in ui.screen()
    j.require("a request comes under a key held down", arrived, ui.screen())
    j.check("and that key is one of its answers", ui.sees("3   Allow, and do not ask again", timeout=5),
            ui.screen())
    j.check("which it did not give", "u undo" not in ui.screen(), ui.screen())
    time.sleep(UNDO + 1)
    j.check("nor later: the command has not run", not os.path.exists(path(allowed))
            and result("Bash", allowed) is None)
    ui.keys("1")
    j.check("a digit, now that it was read, allows it",
            j.wait(lambda: os.path.exists(path(allowed)), 20), ui.screen())

    # ---- between agents ------------------------------------------------------------------------
    ask(SEND.format(other.name))
    j.require("the agent wrote to the other one", j.wait(lambda: result("SendMessage", "HELLO-FRUIT"), 90, 1))
    ui.keys("l")
    j.require("the step has the words its author gave", ui.sees("The fruit is chosen", timeout=20),
              ui.screen())
    to_other = " → " + other.name
    j.check("and its message is not under it yet", to_other not in ui.screen(), ui.screen())
    ui.keys("Enter")
    j.require("Enter unfolds it", ui.sees("HELLO-FRUIT", to_other), ui.screen())
    ui.keys("Down", "Enter")
    j.require("Enter again opens the conversation", ui.sees("⇄"), ui.screen())
    ui.show("a conversation")
    words = "NOTED-" + j.prefix
    ui.keys("Tab", "i")
    ui.type(words)
    ui.keys("Enter")
    j.check("i writes to the agent chosen with tab, which has the message",
            j.wait(lambda: words in str(other.transcript()), 60, 1), ui.screen())
    j.check("and the other one does not", words not in str(agent.transcript()))
    ui.keys("Escape")
    ui.keys("q")
    j.check("q goes back to the tree", ui.sees("[1 Tree]"), ui.screen()[:300])
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("messages-screen", run, sandbox="gamma", description=__doc__)
