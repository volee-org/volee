"""Question: a real agent asks with choices, then with free text, and is answered from volee
or from its own terminal, whichever comes first.

A haiku session is asked to use AskUserQuestion, four times: single choice, free text, multiple choice (space or its number ticks). The question shows in the panel while
Claude Code shows its own dialog; `o` opens it, a number chooses and Enter sends, and the
dialog goes. The second one is answered on the "Other answer" line with typed text. The
fourth is answered in the agent's own terminal: the card leaves. What the agent received is
read in its transcript (the tool result), never in what it says.

    python3 journeys/question.py
"""
import journey as J
import nomux as N

CHOICE = ("Use the AskUserQuestion tool exactly once, with one question \"Which fruit?\" "
          "(header \"Fruit\"), single choice, and exactly these three options: Apple, "
          "Banana, Cherry. Do nothing else, whatever the answer.")
FREE = ("Use the AskUserQuestion tool exactly once, with one question \"Which colour?\" "
        "(header \"Colour\"), single choice, and exactly these two options: Red, Blue. "
        "Do nothing else, whatever the answer.")
MULTI = ("Use the AskUserQuestion tool exactly once, with one question \"Which colours?\" "
         "(header \"Colours\"), multiSelect true, and exactly these three options: Red, Green, "
         "Blue. Do nothing else, whatever the answer.")


TERMINAL = ("Use the AskUserQuestion tool exactly once, with one question \"Which tree?\" "
            "(header \"Tree\"), single choice, and exactly these two options: Oak, Pine. "
            "Do nothing else, whatever the answer.")
# What Claude Code's own question dialog says at its foot.
DIALOG = "enter to select"


def run(j, nomux=False):
    j.require("the journey's daemon starts", j.start_daemon())
    typed = "teal-" + j.prefix

    def asked(agent, needle):
        def find():
            return next((c for c in agent.tool_calls("AskUserQuestion")
                         if needle in str(c["input"])), None)
        return find

    agent = j.agent("ask", CHOICE)
    ui = N.interface(j) if nomux else j.interface()
    if nomux:
        N.check_no_multiplexer(j)
    j.require("the question shows in the panel", ui.card("Which fruit?", "Banana"))
    j.check("and Claude Code shows its own question dialog in the agent's terminal meanwhile",
            agent.pane.sees("Which fruit?", DIALOG, timeout=10), agent.pane.screen()[-400:])
    call = asked(agent, "Which fruit?")
    j.check("while it is held the agent has no answer yet",
            (call() or {}).get("result") is None)
    ui.keys("o")
    j.require("o opens the whole question", ui.sees("Apple", "Cherry", "Other answer"))
    ui.keys("2")
    ui.keys("Enter")
    got = j.wait(lambda: (call() or {}).get("result") is not None and call(), 40)
    j.check("the agent's tool result carries the chosen option, Banana",
            got and "Banana" in got["result"] and "Apple" not in got["result"],
            got and got["result"][:160])
    j.check("the answer was not a refusal", got and not got["error"])
    j.check("the card leaves", ui.lacks("Which fruit?"))
    j.check("and the dialog of the agent's terminal closes by itself",
            agent.pane.lacks(DIALOG, timeout=15), agent.pane.screen()[-400:])

    j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))
    agent.pane.type(FREE, pause=1)
    agent.pane.keys("Enter")
    j.require("a second question reaches the agent",
              j.wait(lambda: any("Which colour?" in text for text in agent.prompts()), 30))
    call = asked(agent, "Which colour?")
    j.require("it shows as a question", ui.card("Which colour?", "Blue"))
    ui.keys("o")
    j.require("o opens it", ui.sees("Red", "Blue", "Other answer"))
    ui.keys("3")
    ui.keys("Enter")
    j.require("Other answer opens a line for free text", ui.sees("YOUR ANSWER", timeout=5))
    ui.type(typed)
    ui.keys("Enter")
    got = j.wait(lambda: (call() or {}).get("result") is not None and call(), 40)
    j.check("the agent's tool result carries the typed text",
            got and typed in got["result"], got and got["result"][:160])
    j.check("and neither listed option", got and "Red" not in got["result"].replace(
        "Which colour?", "") and "Blue" not in got["result"].replace("Which colour?", ""))
    j.check("the card leaves", ui.lacks("Which colour?"))
    j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))
    agent.pane.type(MULTI, pause=1)
    agent.pane.keys("Enter")
    j.require("a multiple choice question reaches the agent",
              j.wait(lambda: any("Which colours?" in text for text in agent.prompts()), 30))
    call = asked(agent, "Which colours?")
    j.require("it shows as a question", ui.card("Which colours?", "Green"))
    ui.keys("o")
    j.require("o opens it", ui.sees("Red", "Green", "Blue", "space tick"))
    ui.keys("1")
    ui.keys("3")
    ui.keys("Enter")
    got = j.wait(lambda: (call() or {}).get("result") is not None and call(), 40)
    j.check("the agent's tool result carries the two ticked options, Red and Blue",
            got and "Red" in got["result"] and "Blue" in got["result"]
            and "Green" not in got["result"].replace("Which colours?", ""),
            got and got["result"][:160])
    j.check("the card leaves", ui.lacks("Which colours?"))
    j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))
    agent.pane.type(TERMINAL, pause=1)
    agent.pane.keys("Enter")
    j.require("a fourth question reaches the agent",
              j.wait(lambda: any("Which tree?" in text for text in agent.prompts()), 30))
    call = asked(agent, "Which tree?")
    j.require("it shows as a question", ui.card("Which tree?", "Pine"))
    j.require("and the agent's terminal shows its dialog",
              agent.pane.sees("Which tree?", DIALOG, timeout=10))
    # Answered where the agent is, not in volee: the second option.
    agent.pane.keys("Down", "Enter")
    got = j.wait(lambda: (call() or {}).get("result") is not None and call(), 40)
    j.check("the agent's tool result carries the option chosen in its terminal, Pine",
            got and "Pine" in got["result"] and "Oak" not in got["result"].replace(
                "Which tree?", ""), got and got["result"][:160])
    j.check("the card leaves volee by itself", ui.lacks("Which tree?"))
    events = [e for e in j.events(agent.session_id) if "AskUserQuestion" in str(e)]
    j.check("volee stored the four questions", len(events) >= 4, "{} events".format(len(events)))
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("question", run, sandbox="alpha", description=__doc__)
