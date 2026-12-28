"""Permission: a real agent asks, the request waits, one answer allows it, another denies it.

A haiku session in manual mode is asked to run a command that needs a permission. The
interface shows the request in Messages, and nothing happens until an answer is sent. What the agent
was answered is read in its transcript and on disk, never in what it says.

    python3 journeys/permission.py
"""
import os

import common as C
import journey as J

PROMPT = ("Use the Bash tool to run exactly this command, once: touch trials/{} . "
          "Do nothing else, whatever the result.")


def run(j):
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.require("the journey's daemon starts", j.start_daemon())
    allowed, denied = j.prefix + "-allowed.txt", j.prefix + "-denied.txt"

    def path(name):
        return os.path.join(j.sandbox.trials, name)

    def call(agent, name):
        return next((call for call in agent.tool_calls("Bash")
                     if name in call["input"].get("command", "")), None)

    def answered(agent, name):
        return j.wait(lambda: (call(agent, name) or {}).get("result") is not None
                      and call(agent, name), 30)

    def card(name):
        return C.request(ui, "touch trials/" + name, "1 Allow", "2 Deny")

    def waits(agent, name):
        asked = j.wait(lambda: call(agent, name), 15)
        j.check("while the request waits, the command has not run: " + name,
                asked and asked["result"] is None and not os.path.exists(path(name)),
                asked and asked["result"])

    agent = j.agent("ask", PROMPT.format(allowed))
    ui = j.interface()

    j.require("the permission the agent asks shows in Messages", card(allowed), ui.screen())
    j.check("the header says one agent waits for you", C.waiting(ui) == 1, ui.screen()[:200])
    waits(agent, allowed)
    j.require("Allow is chosen, then sent", C.answer(ui, "1"), ui.screen())
    result = answered(agent, allowed)
    j.check("it is allowed: the agent got the command's result, not a refusal",
            result and not result["error"], result and result["result"][:100])
    j.check("and the command ran", j.wait(lambda: os.path.exists(path(allowed)), 10))
    j.check("nobody waits any more", C.nobody_waits(ui), ui.screen()[:200])

    j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))
    second = PROMPT.format(denied)
    agent.pane.type(second, pause=1)
    agent.pane.keys("Enter")
    j.require("a second request reaches the agent",
              j.wait(lambda: any(denied in text for text in agent.prompts()), 30))
    j.require("it shows in Messages", card(denied), ui.screen())
    waits(agent, denied)
    j.require("Deny is chosen, then sent", C.answer(ui, "2"), ui.screen())
    result = answered(agent, denied)
    j.check("it is denied: the agent was told the person refused in volee",
            result and result["error"] and "Denied by the user in volee" in result["result"],
            result and result["result"][:100])
    j.check("nobody waits any more", C.nobody_waits(ui), ui.screen()[:200])
    j.check("the command did not run", not os.path.exists(path(denied)))
    events = [event for event in j.events(agent.session_id)
              if "PermissionRequest" in str(event)]
    j.check("volee stored both requests", len(events) >= 2,
            "{} PermissionRequest events".format(len(events)))
    C.back(ui)
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("permission", run, sandbox="gamma", description=__doc__)
