"""Whether Claude Code keeps a question's hook for longer than an hour (ADR 0065).

It takes 65 minutes, so it is in no gate: run it once for a Claude Code version. One haiku
asks a question; nobody answers for 65 minutes; then volee answers it. That the answer
arrives as the tool's result, and not as a message, proves that the hook was still held:
Claude Code took the timeout volee writes (a day) and did not cut it at an hour.

    python3 journeys/long_hold.py
    VOLEE_JOURNEY_HOLD_MINUTES=2 python3 journeys/long_hold.py    # to try the script itself
"""
import os
import time

import common as C
import journey as J
from sound import DIALOG

MINUTES = float(os.environ.get("VOLEE_JOURNEY_HOLD_MINUTES", "65"))
ASK = ("Use the AskUserQuestion tool exactly once, with one question \"Which tree?\" "
       "(header \"Tree\"), single choice, and exactly these two options: Oak, Pine. "
       "Do nothing else, whatever the answer.")


def let_go(j, agent, ui, call, waited):
    """The hook was cut before its time: what the person has then (ADR 0065, point 5)."""
    j.say("the hold ended after {:.0f} to {:.0f} minutes".format(max(0, waited - 1), waited))
    time.sleep(15)
    ui.show("volee, once the hold ended")
    agent.pane.show("the agent, once the hold ended")
    j.check("the question is still shown in volee", ui.sees("Which tree?"))
    j.check("its dialog is still open in its terminal", agent.pane.sees("Which tree?", DIALOG))
    j.check("and nothing answered it", call().get("result") is None, call())
    agent.pane.keys("2")
    j.check("the answer given there is the result of the tool, Pine",
            j.wait(lambda: "Pine" in str(call().get("result")), 40), call())
    j.check("and volee no longer shows it as waiting",
            j.wait(lambda: "Which tree?" not in ui.screen(), 40), ui.screen()[-800:])


def run(j):
    j.require("the journey's daemon starts", j.start_daemon())
    settings = J.read_text(j.hook_settings())
    j.check("the hook of a question is written with a day", "86400" in settings)
    agent = j.agent("long", ASK)
    ui = j.interface()
    j.require("the question shows in Messages", C.request(ui, "Which tree?", "2 Pine"), ui.screen())
    call = lambda: next(iter(agent.tool_calls("AskUserQuestion")), {})
    began = time.time()
    until = began + MINUTES * 60
    held = lambda: ui.sees("Which tree?", "2 Pine", "its terminal asks too", timeout=5)
    while time.time() < until and call().get("result") is None and held():
        time.sleep(min(60, max(1, until - time.time())))
    waited = (time.time() - began) / 60
    if not j.check("after {:.0f} minutes volee still holds it".format(waited),
                   time.time() >= until and held()):
        let_go(j, agent, ui, call, waited)
        return
    j.check("and its dialog is still open", agent.pane.sees("Which tree?", DIALOG))
    j.require("the second answer is chosen, then sent", C.answer(ui, "2"), ui.screen())
    j.check("the answer is the result of the tool, Pine",
            j.wait(lambda: "Pine" in str(call().get("result")), 40), call())
    j.check("and no message was written to the agent", len(agent.prompts()) == 1, agent.prompts())
    C.back(ui)
    ui.keys("q")


if __name__ == "__main__":
    J.main("long-hold", run, sandbox="alpha", description=__doc__)
