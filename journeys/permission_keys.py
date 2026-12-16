"""Permission keys: `a` always allows, `r` denies with a reason, `t` leaves it to the terminal.

A haiku session in manual mode asks for commands that need a permission. `a` allows and
Claude Code's suggested rule means the same command is not asked again; `r` takes a
reason that reaches the agent (its transcript); `t` makes volee let go: the card leaves
volee and the request stays in the agent's own terminal. Proved by the transcript, the
disk and the pane of the agent, never by what the agent says.

    python3 journeys/permission_keys.py
"""
import os

import journey as J

PROMPT = ("Use the Bash tool to run exactly this command, once: {} . "
          "Do nothing else, whatever the result.")


def run(j):
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.config()
    j.require("the journey's daemon starts", j.start_daemon())

    def path(name):
        return os.path.join(j.sandbox.trials, name)

    def call(agent, needle):
        # the latest call of that command
        return next((c for c in agent.tool_calls("Bash")
                     if needle in c["input"].get("command", "")), None)

    def answered(agent, needle):
        return j.wait(lambda: (call(agent, needle) or {}).get("result") is not None
                      and call(agent, needle), 40)

    def card(needle):
        return ui.card("y allow once", needle)

    def ask(command):
        j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))
        agent.pane.type(PROMPT.format(command), pause=1)
        agent.pane.keys("Enter")
        j.require("the request reaches the agent",
                  j.wait(lambda: any(command in text for text in agent.prompts()), 30))

    # `node -e <code>` is a command Claude Code asks for and suggests an exact rule for.
    first = "node -e 1"
    reasoned = "node -e 2"
    left = "node -e 3"
    agent = j.agent("ask", PROMPT.format(first))
    ui = j.interface()

    # a: allow, and Claude Code's suggested rule means it is not asked again.
    j.require("the first request shows as a card", card(first))
    ui.show("the card with its keys")
    ui.keys("a")
    result = answered(agent, first)
    j.check("a allows it: the command ran", result and not result["error"],
            result and result["result"][:100])
    j.check("the card leaves", ui.lacks("y allow once"))
    suggested = [e for e in j.events(agent.session_id) if e["event"] == "PermissionRequest"]
    j.check("Claude Code suggested a rule for it, which `a` applies",
            suggested and "addRules" in str(suggested[0]["payload"].get("permission_suggestions")),
            suggested and suggested[0]["payload"].get("permission_suggestions"))
    j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))
    agent.pane.type(PROMPT.format(first), pause=1)
    agent.pane.keys("Enter")
    j.require("the same request reaches the agent again",
              j.wait(lambda: sum(first in text for text in agent.prompts()) >= 2, 30))
    again = j.wait(lambda: len([c for c in agent.tool_calls("Bash")
                                if first in c["input"].get("command", "")
                                and c["result"] is not None]) >= 2, 40)
    j.check("the same command is not asked again: it ran, with no card in volee",
            again and "y allow once" not in ui.screen(), len(agent.tool_calls("Bash")))
    j.check("and Claude Code asked volee for it only once",
            len([e for e in j.events(agent.session_id) if e["event"] == "PermissionRequest"
                 and first in str(e["payload"].get("tool_input"))]) == 1)

    # r: deny with a reason the agent reads.
    reason = "because" + j.prefix.replace("-", "")
    ask(reasoned)
    j.require("a command of another kind is asked", card(reasoned))
    ui.keys("r")
    ui.type(reason)
    ui.keys("Enter")
    result = answered(agent, reasoned)
    j.check("r denies with the reason: the agent's tool result carries it",
            result and result["error"] and reason in result["result"],
            result and result["result"][:160])

    j.check("the card leaves", ui.lacks("y allow once"))

    # t: volee lets go, the request stays in the agent's terminal.
    ask(left)
    j.require("a third kind is asked", card(left))
    ui.keys("t")
    j.check("the card leaves volee", ui.lacks("y allow once", timeout=15))
    asked = j.wait(lambda: "Do you want to proceed?" in agent.pane.screen()
                   and left in agent.pane.screen(), 20)
    agent.pane.show("the agent's terminal after t")
    j.check("the request is in the agent's own terminal", asked)
    j.check("nothing was decided: the command has no result",
            (call(agent, left) or {}).get("result") is None)
    agent.pane.keys("Escape")
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("permission-keys", run, sandbox="alpha", description=__doc__)
