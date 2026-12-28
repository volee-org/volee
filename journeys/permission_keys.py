"""The other answers to a permission: always allow, deny with a reason, leave it to the terminal.

A haiku session in manual mode asks for commands that need a permission. `a` chooses to allow
and not to ask again, and allows nothing by itself: once it is sent, Claude Code's suggested
rule means the same command is not asked again. `i` denies with a reason that reaches the agent
(its transcript). `t` chooses to let the terminal ask: volee holds the request no more, and it
stays in the agent's own terminal. Proved by the transcript, the
disk and the pane of the agent, never by what the agent says.

    python3 journeys/permission_keys.py
"""
import os
import time

import common as C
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
        return C.request(ui, needle, "1 Allow", "2 Deny")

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
    j.require("the first request shows in Messages", card(first), ui.screen())
    ui.show("the request with its answers")
    j.require("a chooses to allow it and not to be asked again", C.pick(ui, "a"), ui.screen())
    time.sleep(7)
    j.check("and sends nothing by itself", (call(agent, first) or {}).get("result") is None)
    ui.keys("Enter")
    j.require("Enter sends it", C.left(ui), ui.screen())
    result = answered(agent, first)
    j.check("it is allowed: the command ran", result and not result["error"],
            result and result["result"][:100])
    j.check("nobody waits any more", C.nobody_waits(ui), ui.screen()[:200])
    suggested = [e for e in j.events(agent.session_id) if e["event"] == "PermissionRequest"]
    j.check("Claude Code suggested a rule for it, which that answer applies",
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
    j.check("the same command is not asked again: it ran, and volee asks nothing",
            again and not C.waiting(ui), len(agent.tool_calls("Bash")))
    j.check("and Claude Code asked volee for it only once",
            len([e for e in j.events(agent.session_id) if e["event"] == "PermissionRequest"
                 and first in str(e["payload"].get("tool_input"))]) == 1)

    # i: deny with a reason the agent reads.
    reason = "because" + j.prefix.replace("-", "")
    ask(reasoned)
    j.require("a command of another kind is asked", card(reasoned), ui.screen())
    j.require("i writes the reason, and Enter sends it", C.in_words(ui, reason), ui.screen())
    result = answered(agent, reasoned)
    j.check("it is denied with the reason: the agent's tool result carries it",
            result and result["error"] and reason in result["result"],
            result and result["result"][:160])

    j.check("nobody waits any more", C.nobody_waits(ui), ui.screen()[:200])

    # t: volee lets go, the request stays in the agent's terminal.
    ask(left)
    j.require("a third kind is asked", card(left), ui.screen())
    j.require("t chooses to let its own terminal ask, and Enter sends it", C.answer(ui, "t"),
              ui.screen())
    j.check("volee takes no answer to it any more", ui.lacks("1 Allow", timeout=15), ui.screen())
    asked = j.wait(lambda: "Do you want to proceed?" in agent.pane.screen()
                   and left in agent.pane.screen(), 20)
    agent.pane.show("the agent's terminal after t")
    j.check("the request is in the agent's own terminal", asked)
    j.check("nothing was decided: the command has no result",
            (call(agent, left) or {}).get("result") is None)
    agent.pane.keys("Escape")
    C.back(ui)
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("permission-keys", run, sandbox="alpha", description=__doc__)
