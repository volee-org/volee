"""Permission: a real agent asks, the card waits, `y` allows it and `n` denies it.

A haiku session in manual mode is asked to run a command that needs a permission. The
interface shows the request and nothing happens until a key is pressed. What the agent
was answered is read in its transcript and on disk, never in what it says.

    python3 journeys/permission.py
"""
import os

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
        return ui.card("y allow once", "touch trials/" + name)

    def waits(agent, name):
        asked = j.wait(lambda: call(agent, name), 15)
        j.check("while the card waits, the command has not run: " + name,
                asked and asked["result"] is None and not os.path.exists(path(name)),
                asked and asked["result"])

    agent = j.agent("ask", PROMPT.format(allowed))
    ui = j.interface()

    j.require("the permission the agent asks shows as a card", card(allowed))
    j.check("the header says one agent waits for you", ui.sees("1 waits for you"))
    waits(agent, allowed)
    ui.keys("y")
    result = answered(agent, allowed)
    j.check("y allows it: the agent got the command's result, not a refusal",
            result and not result["error"], result and result["result"][:100])
    j.check("and the command ran", j.wait(lambda: os.path.exists(path(allowed)), 10))
    j.check("the card leaves", ui.lacks("y allow once"))

    j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))
    second = PROMPT.format(denied)
    agent.pane.type(second, pause=1)
    agent.pane.keys("Enter")
    j.require("a second request reaches the agent",
              j.wait(lambda: any(denied in text for text in agent.prompts()), 30))
    j.require("it shows as a card", card(denied))
    waits(agent, denied)
    ui.keys("n")
    result = answered(agent, denied)
    j.check("n denies it: the agent was told the person refused in volee",
            result and result["error"] and "Denied by the user in volee" in result["result"],
            result and result["result"][:100])
    j.check("the card leaves", ui.lacks("y allow once"))
    j.check("the command did not run", not os.path.exists(path(denied)))
    events = [event for event in j.events(agent.session_id)
              if "PermissionRequest" in str(event)]
    j.check("volee stored both requests", len(events) >= 2,
            "{} PermissionRequest events".format(len(events)))
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("permission", run, sandbox="gamma", description=__doc__)
