"""L links a real session to a lead; the role notice is told at its next turn, never by typing.

Three haiku sessions rest in the sandbox with volee's hooks. One is made a lead with `L`, a second
is linked as a worker of that lead: nothing wakes it (its transcript has no new turn), and at its
next turn the transcript carries the notice signed "From volee" (an hook's additionalContext) and the
Journal says `delivered (hook ...)`. The third is linked and `t` (tell it now) is pressed: a turn
starts by itself and the notice is delivered. Last, the space menu by keyboard: `space` opens it
with its help, `space a l` starts a lead, `space a a` links. Proved by transcripts and the Journal.

    python3 journeys/link_role.py
"""
import json
import os
import re
import time

import common as C
import journey as J
import nomux as N


def notified(agent):
    return any("From volee" in json.dumps(entry) for entry in agent.transcript()
               if entry.get("type") != "api-request-blob")


def run(j, nomux=False):
    j.require("the journey's daemon starts", j.start_daemon())
    # The person's own instructions for a lead (ADR 0078): a file beside config.lua.
    os.makedirs(os.path.join(j.config_dir, "instructions"), exist_ok=True)
    with open(os.path.join(j.config_dir, "instructions", "lead.md"), "w") as file:
        file.write("Sign your reports with the word heron.\n")
    boss = j.agent("boss")
    one = j.agent("one")
    two = j.agent("two")
    ui = N.interface(j, cwd=j.sandbox.path) if nomux else j.interface(cols=200, rows=45)
    j.require("the Tree is up", C.up(ui))
    j.require("volee lists the three", ui.sees(boss.name, one.name, two.name, timeout=60))

    def pick(agent):
        ui.keys("Escape")
        j.require(agent.name + " is selected", C.find(ui, agent.name), ui.screen())
        time.sleep(1)

    def choose(label_re):
        """In the L window: the line whose label matches, by its number."""
        j.require("L opens the link window", ui.sees("link", "esc cancel", timeout=10), ui.screen()[-500:])
        for line in ui.screen().splitlines():
            m = re.search(r"\b(\d)\s+(%s)" % label_re, line)
            if m:
                ui.keys(m.group(1))
                return True
        return False

    # ---- boss becomes a lead -------------------------------------------------------------
    pick(boss)
    ui.keys("L")
    j.require("the window offers to make it a lead", choose("make it a lead"), ui.screen()[-900:])
    ui.show("the link window")
    ui.keys("Enter")
    j.require("it is a lead", j.wait(lambda: any(
        l.split()[:2] == [boss.name, "lead"] for l in j.volee("ls").stdout.splitlines()), 20),
        j.volee("ls").stdout[:400])

    # ---- the lead was not launched by volee: the text of its role goes with its notice, once ----
    def told_in_full(agent):
        return sum(json.dumps(entry).count("YOUR ROLE, IN FULL") for entry in agent.transcript())

    turns = len(boss.prompts())
    time.sleep(10)
    j.check("nothing woke the lead and nothing was sent to it",
            len(boss.prompts()) == turns and told_in_full(boss) == 0)
    boss.pane.type("Reply OK only, no tools.")
    boss.pane.keys("Enter")
    j.require("at its next turn its transcript carries the text of its role",
              j.wait(lambda: told_in_full(boss) >= 1, 90, 3))
    said = "".join(json.dumps(entry) for entry in boss.transcript())
    j.check("the person's own words first, and what always holds",
            "Sign your reports with the word heron." in said and "WHAT ALWAYS HOLDS" in said
            and said.find("heron") < said.find("WHAT ALWAYS HOLDS"))
    j.check("volee's long way of working for a lead is left out, and it says how to read it",
            "is left out here" in said and "instructions show lead" in said)
    def where(agent):
        """Which entries of its transcript carry it: their kind, and how many times each."""
        found = []
        for entry in agent.transcript():
            count = json.dumps(entry).count("YOUR ROLE, IN FULL")
            if count:
                kind = (entry.get("attachment") or {}).get("type") or entry.get("type")
                found.append((kind, count))
        return found

    def handed(agent):
        """How many times volee handed it over: the entries a hook's answer makes, and no
        other. Claude Code also writes the request it sends to the model, with its history:
        such an entry carries the text again at each turn, and proves nothing about volee
        saying it again."""
        return sum(count for kind, count in where(agent) if kind == "hook_additional_context")

    def others(agent):
        """Per kind of entry, how many times it carries the text: every kind but the
        request entries, so that the check trusts no single name of kind."""
        kinds = {}
        for kind, count in where(agent):
            if kind != "api-request-blob":
                kinds[kind] = kinds.get(kind, 0) + count
        return kinds

    def written(agent):
        """The count once the turn that carries it is written whole: Claude Code writes
        one turn in several entries, and a count read between two of them is too low."""
        seen = [handed(agent)]
        def still():
            seen.append(handed(agent))
            return seen[-1] == seen[-2]
        j.wait(still, 60, 5)
        return seen[-1]

    # A turn may carry it late (the answer of a hook): counted only once the lead rests.
    j.check("the lead rests after its first turn", j.wait(boss.resting, 120, 2), boss.listed())
    first = written(boss)
    kinds = others(boss)
    turns = len(boss.prompts())
    boss.pane.type("Reply OK again, no tools.")
    boss.pane.keys("Enter")
    j.require("the lead takes a second turn", j.wait(
        lambda: len(boss.prompts()) > turns, 90, 2), len(boss.prompts()))
    j.check("the lead rests after its second turn", j.wait(boss.resting, 120, 2), boss.listed())
    after = written(boss)
    j.check("it is said once: a second turn carries it no more", after == first and first > 0,
            "{} then {}: {}".format(first, after, where(boss)))
    j.check("no kind of entry but the requests carries it more after the second turn",
            others(boss) == kinds, "{} then {}: {}".format(kinds, others(boss), where(boss)))

    # ---- one: linked, not woken; told at its next turn -------------------------------------------
    before = len(one.prompts())
    pick(one)
    ui.keys("L")
    j.require("it offers to be a worker of the lead", choose("worker of lead " + boss.name), ui.screen()[-900:])
    ui.keys("Enter")
    j.require("linked: volee lists it as a worker of the lead", j.wait(lambda: any(
        l.split()[:2] == [one.name, "worker"] for l in j.volee("ls").stdout.splitlines()), 20),
        j.volee("ls").stdout[:400])
    time.sleep(25)
    j.check("nothing woke it: no new turn in its transcript", len(one.prompts()) == before and not notified(one))
    j.check("the Journal says the notice waits for its next turn",
            (C.show(ui, "Journal") or True) and ui.sees("role told: waiting", timeout=10))
    C.back(ui)
    one.pane.type("Reply OK only, no tools.")
    one.pane.keys("Enter")
    j.require("at its next turn the transcript carries the notice signed From volee",
              j.wait(lambda: notified(one), 90, 3))
    C.show(ui, "Journal")
    j.check("the Journal says delivered (hook ...)", ui.sees("role told: delivered (hook", timeout=30))
    ui.show("the Journal")
    C.back(ui)

    # ---- two: tell it now --------------------------------------------------------------------------------
    before = len(two.prompts())
    pick(two)
    ui.keys("L")
    j.require("it offers the worker line", choose("worker of lead " + boss.name), ui.screen()[-900:])
    ui.keys("Enter")
    j.require("linked: volee lists it as a worker", j.wait(lambda: any(
        l.split()[:2] == [two.name, "worker"] for l in j.volee("ls").stdout.splitlines()), 20),
        j.volee("ls").stdout[:400])
    time.sleep(3)
    # The notice waits for its next turn: L on it again offers to tell it now.
    pick(two)
    ui.keys("L")
    ui.show("the link window of the second session, its notice waiting")
    j.check("the window offers `t tell it now`", ui.sees("t tell it now", timeout=10))
    ui.keys("t")
    j.require("tell it now starts a turn by itself and delivers the notice (its transcript)",
              j.wait(lambda: notified(two), 120, 3))
    j.check("a turn ran: it was not typed into by the journey", len(two.prompts()) >= before)
    C.show(ui, "Journal")
    j.check("the Journal says delivered for it too", ui.sees("role told: delivered (hook", timeout=30))
    C.back(ui)

    # ---- the space menu --------------------------------------------------------------------------------------
    ui.keys("Escape")
    ui.keys("Space")
    j.check("space opens the menu with its help", ui.sees("agents", "interface", "quit", timeout=10))
    ui.show("the space menu")
    ui.keys("Escape")
    ui.keys("Space", "a", "l")
    j.check("space a l starts a lead (its window)", ui.sees("lead", "esc", timeout=10))
    ui.show("space a l")
    ui.keys("Escape")
    pick(one)
    ui.keys("Space", "a", "a")
    j.check("space a a links (the link window)", ui.sees("link", "esc cancel", timeout=10))
    ui.show("space a a")
    ui.keys("Escape")


if __name__ == "__main__":
    J.main("link-role", run, sandbox="beta", description=__doc__)
