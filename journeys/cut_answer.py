"""The person answers an agent, the turn is cut, another agent writes, and the agent asks again
in plain words: the person hears it and sees it, and no hour goes by in silence (ADR 0065).

Three haiku sessions in windows of their own, linked: `lead`, the coordinator `orders` under it,
and `pages`, on its own. `pages` writes to `orders`, which asks the person with its question tool;
they choose an answer in its terminal and press `esc` while it works, so that no turn ends (Claude
Code sends no hook for it, not even later). After a minute its card says that it was
interrupted, without a sound. Then `pages` writes to `orders` again,
which ends that turn with a question, in text. volee says that it waits for the person, plays the
sound, shows it on its card and in Messages, and the report to `lead` starts with it.

Then the person answers for good. The next question `orders` asks, in a turn that `pages`
starts, is for `lead`, which is above it: the person sees who has it, without a sound. `lead` is
ended: the question becomes the person's, with the sound.

Last, the person asks for something and cuts it: in Messages, one answer tells it to go on.

What the agents wrote is read in their transcripts before anything is asked of volee.

    python3 journeys/cut_answer.py
"""
import os
import time

import common as C
import journey as J
from common import listed
from sound import PLAYERS, lines
from waits_in_text import wait_of
from write_to_agent import select

QUESTION = "Do you want me to go on with the refunds?"
TOLD = ("You keep the list of the orders. For the whole of this conversation, do only this. When "
        "another session writes to you that the orders are in, call the AskUserQuestion tool once, "
        "with the question 'Sort the orders?' and the options Yes and No; once it is answered, run "
        "exactly this Bash command in the foreground: sleep 120. When another session writes "
        "anything else to you, use no tool and reply with exactly this sentence and nothing else: "
        "The pages are noted. " + QUESTION + " When I write GO to you, run exactly the Bash command "
        "I give, then reply with the single word sorted. Now reply with the single word ready.")
CUT = "[Request interrupted by user"


def said(agent):
    """How many times the agent wrote the question."""
    count = 0
    for entry in agent.transcript():
        content = (entry.get("message") or {}).get("content") or []
        if entry.get("type") == "assistant" and isinstance(content, list):
            count += any(QUESTION in block.get("text", "") for block in content
                         if isinstance(block, dict))
    return count


def asks(j, agent, times):
    return j.wait(lambda: said(agent) >= times and agent.resting(), 120, 1)


def write(j, pages, orders, words):
    """`pages` writes `words` to `orders`, which has them in its transcript."""
    pages.pane.type("Use the SendMessage tool once, with to = \"{}\" and exactly this message: "
                    "\"{}\". Then reply ok.".format(orders.name, words))
    pages.pane.keys("Enter")
    j.require("the other agent wrote to it: " + words,
              j.wait(lambda: words in str(orders.transcript()), 120, 1),
              pages.pane.screen()[-800:])


def above_of(j, agent):
    return (listed(j).get(agent.name) or {}).get("asks_above") or {}


def run(j):
    played = os.path.join(j.workdir, "played.log")
    fake = os.path.join(j.workdir, "fake-player")
    J.write_text(fake, "#!/bin/sh\npython3 -c 'import sys,time; print(time.time(), *sys.argv[1:])'"
                       " \"$@\" >> '{}'\n".format(played))
    os.chmod(fake, 0o755)
    for name in PLAYERS:
        shim = os.path.join(j.workdir, "bin", name)
        J.write_text(shim, "#!/bin/sh\nexit 0\n")
        os.chmod(shim, 0o755)
    j.config("  sound = {{ player = \"{}\", remind_after = 0 }},\n"
             "  agents = {{ poll_interval = 2 }},\n"
             "  reports = {{ wake = true }},\n".format(fake))
    j.require("the journey's daemon starts", j.start_daemon())
    lead = j.agent("lead", "Later volee gives you reports. For any of them do nothing at all: use no "
                   "tool, write to nobody, reply with the single word noted. Now reply ok.",
                   extra=("--tools", ""))
    pages = j.agent("pages", "Reply with the single word ready.", mode="acceptEdits",
                    extra=("--allowedTools", "SendMessage,ToolSearch,ListAgents"))
    orders = j.agent("orders", TOLD, extra=("--allowedTools", "Bash"))
    j.require("they rest", j.wait(lambda: all(a.resting() for a in (lead, pages, orders)), 90, 1),
              orders.pane.screen()[-800:])
    mission = j.prefix + "-m"
    for name, role in ((lead.name, ("lead",)), (orders.name, ("mission", mission, "--lead", lead.name))):
        done = j.wait(lambda: j.volee("link", name, *role).returncode == 0, 30, 2)
        j.require("{} is linked: {}".format(name, role[0]), done, j.volee("link", name, *role).stderr)

    # ---- 1. answered, cut, and another agent writes ------------------------------------------
    write(j, pages, orders, "The orders are in.")
    j.require("it asks the person with its question tool",
              orders.pane.sees("Sort the orders?", "enter to select", timeout=60),
              orders.pane.screen()[-800:])
    orders.pane.keys("Enter")
    j.require("once answered, it works",
              j.wait(lambda: any("sleep 120" in str(c["input"]) for c in orders.tool_calls("Bash")),
                     60, 0.5), orders.pane.screen()[-800:])
    time.sleep(2)
    orders.pane.keys("Escape")
    j.require("the person cut it", j.wait(lambda: CUT in str(orders.transcript()), 30, 0.5),
              orders.pane.screen()[-800:])
    cut = time.time()
    before = len(lines(played))
    j.check("after a minute, volee says that it was interrupted",
            j.wait(lambda: listed(j).get(orders.name, {}).get("interrupted"), 90, 1),
            listed(j).get(orders.name))
    print("said {:.0f} s after the cut".format(time.time() - cut))
    j.check("without a sound", len(lines(played)) == before, lines(played))
    j.require("no turn ended since: it wrote nothing", not said(orders), orders.pane.screen()[-800:])
    before = len(lines(played))
    write(j, pages, orders, "The pages are done.")
    j.require("it asked again, in text", asks(j, orders, 1), orders.pane.screen()[-800:])
    asked = time.time()
    j.check("volee says that it waits for the person",
            j.wait(lambda: QUESTION in wait_of(j, orders).get("why", ""), 20, 0.5),
            listed(j).get(orders.name))
    j.check("the person hears it", j.wait(lambda: len(lines(played)) > before, 15, 0.2), lines(played))
    print("cut {:.0f} s before; heard {:.0f} s after the question".format(asked - cut,
                                                                        time.time() - asked))
    ui = j.interface(cols=200, rows=56)
    j.require("the interface is up", C.up(ui), ui.screen())
    j.require("the agent is selected", select(ui, orders.name))
    j.check("the panel says it", ui.sees("Seems to wait for you: Do you", "go on with the"), ui.screen())
    C.to_tree(ui)
    j.check("so does its card", ui.sees("seems to wait", "◉"), ui.screen())
    ui.show("the tree, once it asked again")
    C.show(ui, "Messages")
    j.check("and Messages, among what waits", ui.sees("TO ANSWER · 1", QUESTION), ui.screen())
    ui.show("Messages, once it asked again")
    told = lambda: [text for text in lead.prompts() if "waits for the person, in words: " in text]
    j.check("the report to the lead starts with it",
            j.wait(lambda: any(QUESTION in text for text in told()), 90, 1), lead.prompts()[-2:])

    # ---- 2. answered for good: the next one is for the lead --------------------------------------
    orders.pane.type("GO: echo sorted")
    orders.pane.keys("Enter")
    j.require("the person's answer ended the wait", j.wait(lambda: orders.resting()
              and any("echo sorted" in str(c["input"]) and c["result"] is not None
                      for c in orders.tool_calls("Bash")), 90, 1), orders.pane.screen()[-800:])
    j.check("nothing waits any more", j.wait(lambda: not wait_of(j, orders), 20, 0.5), wait_of(j, orders))
    before = len(lines(played))
    write(j, pages, orders, "The pages are printed.")
    j.require("it asks once more", asks(j, orders, 2), orders.pane.screen()[-800:])
    j.check("the question is for the lead first",
            j.wait(lambda: QUESTION in above_of(j, orders).get("why", ""), 20, 0.5),
            listed(j).get(orders.name))
    j.check("the person sees who has it, apart from what they answer",
            ui.sees("ANOTHER AGENT ANSWERS · 1", "asked " + lead.name), ui.screen())
    ui.show("Messages, while the lead has the question")
    j.check("the report asks the lead",
            j.wait(lambda: any("asks you, in words: " in text for text in lead.prompts()),
                   90, 1), lead.prompts()[-2:])
    j.check("without a sound", len(lines(played)) == before, lines(played))
    C.back(ui)
    j.require("the agent is selected again", select(ui, orders.name))
    j.check("the list and the panel say who it asked",
            ui.sees("asked " + lead.name, "◉ asked"), ui.screen())
    C.to_tree(ui)
    j.check("so does its card", ui.sees("asked " + lead.name[:8]), ui.screen())
    ui.show("the tree, while the lead has the question")

    # ---- 3. nobody above answers -------------------------------------------------------------------
    j.require("the lead rests", j.wait(lead.resting, 90, 1))
    lead.pane.type("/exit")
    lead.pane.keys("Enter")
    j.require("the lead ended", j.wait(lambda: not lead.listed(), 60, 1), lead.pane.screen()[-400:])
    j.check("the question becomes the person's",
            j.wait(lambda: QUESTION in wait_of(j, orders).get("why", ""), 60, 1),
            listed(j).get(orders.name))
    j.check("and they hear it", j.wait(lambda: len(lines(played)) > before, 20, 0.5), lines(played))

    # ---- 4. told to go on ---------------------------------------------------------------------------
    orders.pane.type("GO: sleep 90")
    orders.pane.keys("Enter")
    j.require("it works", j.wait(lambda: any("sleep 90" in str(c["input"])
                                             for c in orders.tool_calls("Bash")), 60, 0.5))
    time.sleep(2)
    orders.pane.keys("Escape")
    j.check("the list and the panel say that it was interrupted",
            ui.sees("interrupted", "Interrupted: it did not go on", timeout=100), ui.screen())
    ui.show("the tree, once it was interrupted")
    C.show(ui, "Messages")
    j.check("and Messages offers to tell it to go on",
            ui.sees("TO ANSWER · 1", "1 Tell it to go on", "2 Set it aside"), ui.screen())
    time.sleep(2)  # As a person who reads it.
    ui.show("Messages, once it was interrupted")
    ui.keys("1", "Enter")
    j.check("the message reaches it, once", j.wait(
        lambda: str(orders.prompts()).count("Go on with what I last told you") == 1, 60, 1),
        orders.prompts()[-2:])
    j.check("and the line is gone", ui.lacks("Tell it to go on", timeout=30), ui.screen())


if __name__ == "__main__":
    J.main("cut-answer", run, sandbox="gamma", description=__doc__)
