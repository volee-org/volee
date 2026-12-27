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

import journey as J
from sound import DIALOG

MINUTES = float(os.environ.get("VOLEE_JOURNEY_HOLD_MINUTES", "65"))
ASK = ("Use the AskUserQuestion tool exactly once, with one question \"Which tree?\" "
       "(header \"Tree\"), single choice, and exactly these two options: Oak, Pine. "
       "Do nothing else, whatever the answer.")


def run(j):
    j.require("the journey's daemon starts", j.start_daemon())
    settings = J.read_text(j.hook_settings())
    j.check("the hook of a question is written with a day", "86400" in settings)
    agent = j.agent("long", ASK)
    ui = j.interface()
    j.require("the question shows in the panel", ui.card("Which tree?", "Pine"))
    call = lambda: next(iter(agent.tool_calls("AskUserQuestion")), {})
    until = time.time() + MINUTES * 60
    while time.time() < until:
        time.sleep(min(60, max(1, until - time.time())))
        if call().get("result") is not None or not ui.sees("Which tree?", timeout=5):
            break
    waited = MINUTES - (until - time.time()) / 60
    j.require("after {:.0f} minutes volee still holds it".format(waited),
              time.time() >= until and ui.sees("Which tree?", "answer here", timeout=5),
              ui.screen()[-800:])
    j.check("and its dialog is still open", agent.pane.sees("Which tree?", DIALOG))
    ui.keys("o")
    j.require("o opens it", ui.sees("Oak", "Pine", "Other answer"))
    ui.keys("2", "Enter")
    j.check("the answer is the result of the tool, Pine",
            j.wait(lambda: "Pine" in str(call().get("result")), 40), call())
    j.check("and no message was written to the agent", len(agent.prompts()) == 1, agent.prompts())
    ui.keys("q")


if __name__ == "__main__":
    J.main("long-hold", run, sandbox="alpha", description=__doc__)
