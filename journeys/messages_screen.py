"""Messages, by its keys: choosing sends nothing, Enter sends, and an answer can be taken back.

Three haiku sessions. The first asks questions and permissions, which are answered in the
window at four sizes: one answer, several, the person's own words, a refusal. An answer is
taken back after four seconds, another one leaves by itself after five. A request arrives
under a key held down, one is answered in the agent's terminal while the person writes, two
come one after the other, and volee is left while an answer waits. The second one commits, and
its finished work is read, then merged, from To review. The first then writes to the third, and `i` in
their conversation writes to it. What an agent received is read in its transcript and in the
sandbox, never in what it says.

    python3 journeys/messages_screen.py
"""
import os
import time

import common as C
import journey as J
import livekit as K

ASK = ("Use the AskUserQuestion tool exactly once, with one question \"{}\" (header \"Fruit\"), "
       "{}, and exactly these three options: Apple, with the description \"It is red.\", Banana, "
       "with the description \"It is yellow.\", and Cherry, with the description \"It is "
       "small.\" Do nothing else, whatever the answer.")
TOUCH = "Use the Bash tool to run exactly: touch trials/{} . Nothing else, whatever the result."
TWO = ("Use the Bash tool twice, one call after the other, never both at once: first run exactly "
       "touch trials/{} , wait for its result, then run exactly touch trials/{} . Nothing else, "
       "whatever the results.")
SEND = ("Use the SendMessage tool once, with to = \"{}\", summary \"The fruit is chosen\" and exactly "
        "this message: \"The fruit is chosen. HELLO-FRUIT\". Then reply ok.")
WORK = ("Create the file trials/{0} containing exactly one line: first. Then run `git add "
        "trials/{0}` and `git commit -m \"feat: add the first line\"`. Nothing else, whatever "
        "the result.")
# What the screen promises: five seconds to take an answer back.
UNDO = 5
SIZES = ((280, 84), (200, 56), (120, 40), (80, 24))


def run(j):
    j.config("agents = { poll_interval = 2 },")
    j.require("the journey's daemon starts", j.start_daemon())
    os.makedirs(j.sandbox.trials, exist_ok=True)
    other = j.agent("reader")
    agent = j.agent("writer", ASK.format("Which fruit?", "single choice"),
                    extra=("--allowedTools", "SendMessage,ToolSearch,ListAgents"))
    ui = j.interface(cols=200, rows=56)
    # A key typed before the interface is there is lost.
    j.require("volee lists them", ui.sees(agent.name[:18], other.name[:18], timeout=60), ui.screen())

    def result(tool, words):
        found = next((c for c in agent.tool_calls(tool) if words in str(c["input"])), None)
        return found if found and found["result"] is not None else None

    def asked(tool, words):
        return any(words in str(c["input"]) for c in agent.tool_calls(tool))

    def answered(tool, words, timeout=40):
        return j.wait(lambda: result(tool, words), timeout, 0.2)

    def ask(words):
        """Gives the agent its next task, once it rests."""
        j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))
        agent.pane.type(words, pause=1)
        agent.pane.keys("Enter")

    def path(name):
        return os.path.join(j.sandbox.trials, name)

    def at_every_size(title):
        for cols, rows in SIZES:
            K.tmux_window_size(j, ui, cols, rows)
            time.sleep(0.8)
            ui.show("{} at {}x{}".format(title, cols, rows))
        K.tmux_window_size(j, ui, 200, 56)
        time.sleep(0.8)

    # ---- one answer: chosen, sent, taken back, sent again -------------------------------------
    j.require("the top line says that one waits", ui.sees("1 waits for you", timeout=90), ui.screen())
    ui.keys("M")
    j.require("the question is whole, with what each answer does",
              ui.card("Which fruit?", "1 Apple", "It is red.", "2 Banana", "3 Cherry"), ui.screen())
    j.check("it says that the terminal asks too", "its terminal asks too" in ui.screen(), ui.screen())
    j.check("as it does", agent.pane.sees("Which fruit?", timeout=5))
    at_every_size("a question")
    ui.keys("Enter")
    j.check("Enter with nothing chosen says so", ui.sees("Nothing is chosen", timeout=3), ui.screen())
    ui.keys("2")
    time.sleep(UNDO + 2)
    j.check("a digit alone sends nothing, however long one waits",
            result("AskUserQuestion", "Which fruit?") is None and "u undo" not in ui.screen())
    at_every_size("an answer chosen")
    pressed = time.time()
    ui.keys("Enter", pause=0)
    j.require("the answer waits, and says for how long", ui.sees("leaves in", "u undo", timeout=2),
              ui.screen())
    j.check("whoever was answered waits no more, on the top line either",
            C.nobody_waits(ui, 2), ui.screen()[:200])
    time.sleep(max(0, pressed + 4 - time.time()))
    ui.keys("u")
    j.check("u takes it back after four seconds", ui.sees("Taken back", timeout=3), ui.screen())
    j.check("and that agent waits again", ui.sees("1 waits for you", timeout=3))
    time.sleep(UNDO + 2)
    j.check("the agent has no answer, after the delay too",
            result("AskUserQuestion", "Which fruit?") is None)
    pressed = time.time()
    ui.keys("Enter", pause=0)
    at = answered("AskUserQuestion", "Which fruit?")
    waited = time.time() - pressed
    j.check("what was chosen is still there: Enter sends it, and the agent has Banana",
            at and "Banana" in at["result"] and "Apple" not in at["result"], at)
    j.check("not before its {} seconds".format(UNDO), waited >= UNDO - 0.2, "{:.1f} s".format(waited))
    ui.keys("u")
    j.check("u is too late then, and says so", ui.sees("not taken back", timeout=3), ui.screen())

    # ---- a permission, refused with the arrows --------------------------------------------------
    denied, allowed = j.prefix + "-denied.txt", j.prefix + "-allowed.txt"
    ask(TOUCH.format(denied))
    j.require("a permission shows its command", C.request(ui, "$ touch trials/" + denied, "1 Allow", "2 Deny"),
              ui.screen())
    at_every_size("a permission")
    ui.keys("Down", "Escape", "M", pause=1)
    j.check("a choice does not outlive the window: it opens again on the request, nothing chosen",
            ui.sees("$ touch trials/" + denied, "Choose with", timeout=5), ui.screen())
    ui.keys("Enter")
    time.sleep(UNDO + 2)
    j.check("and Enter sends nothing then", result("Bash", denied) is None
            and not os.path.exists(path(denied)) and "u undo" not in ui.screen(), ui.screen())
    ui.keys("Down", "Down")
    j.check("the arrows choose, and send nothing", ui.sees("Send", "Deny", timeout=3)
            and result("Bash", denied) is None, ui.screen())
    ui.keys("Enter", pause=0)
    j.check("a refusal can be taken back too", ui.sees("u undo", timeout=2), ui.screen())
    got = answered("Bash", denied)
    j.check("the agent was told no, and nothing ran",
            got and got["error"] and "Denied by the user in volee" in got["result"]
            and not os.path.exists(path(denied)), got)

    # ---- typed as it arrives ----------------------------------------------------------------------
    ui.keys("Enter")  # From the answer that left: nothing is on the screen now.
    ask(TOUCH.format(allowed))
    arrived = None
    until = time.time() + 60
    while time.time() < until and not arrived:
        j.tmux("send-keys", "-t", ui.window, "1", "Enter")
        arrived = "$ touch trials/" + allowed in ui.screen()
    j.require("a request comes under keys held down", arrived, ui.screen())
    time.sleep(UNDO + 2)
    j.check("which answered nothing", not os.path.exists(path(allowed))
            and result("Bash", allowed) is None and "u undo" not in ui.screen(), ui.screen())
    ui.keys("1", "Enter")
    j.check("read, then chosen and sent, it runs",
            j.wait(lambda: os.path.exists(path(allowed)), UNDO + 20), ui.screen())

    # ---- several answers, with words ----------------------------------------------------------------
    ask(ASK.format("Which fruits?", "with multiSelect true"))
    j.require("a question that takes several answers", C.request(ui, "Which fruits?", "[ ] Apple"), ui.screen())
    ui.keys("1", "3")
    j.check("digits tick", ui.sees("[x] Apple", "[ ] Banana", "[x] Cherry", timeout=3), ui.screen())
    at_every_size("several answers")
    ui.keys("3", "i")
    ui.type("and a pear")
    ui.keys("Enter")
    got = answered("AskUserQuestion", "Which fruits?")
    j.check("the agent has what is ticked and the words, and not what was unticked",
            got and "Apple, and a pear" in got["result"], got)

    # ---- the person's own words -----------------------------------------------------------------------
    ask(ASK.format("Which snack?", "single choice"))
    j.require("another question", C.request(ui, "Which snack?", "1 Apple"), ui.screen())
    ui.keys("i")
    ui.type("no 1 of them, yes a nut")
    j.check("no letter of it acted", ui.sees("no 1 of them, yes a nut", timeout=3)
            and result("AskUserQuestion", "Which snack?") is None, ui.screen())
    ui.keys("Enter")
    got = answered("AskUserQuestion", "Which snack?")
    j.check("the agent has the words", got and "no 1 of them, yes a nut" in got["result"], got)

    # ---- answered in the terminal while the person writes ------------------------------------------------
    ask(ASK.format("Which drink?", "single choice"))
    j.require("one that will leave", C.request(ui, "Which drink?", "1 Apple"), ui.screen())
    ui.keys("i")
    ui.type("half of my ")
    agent.pane.keys("Enter")
    j.require("the terminal answers first", answered("AskUserQuestion", "Which drink?"))
    j.require("volee says that it is gone, and keeps the text", ui.sees("is gone", "half of my"),
              ui.screen())
    ui.type("sentence")
    j.check("the end of the sentence goes with it", ui.sees("half of my sentence", timeout=3), ui.screen())
    ui.show("a request that left under the words")
    time.sleep(1)
    ui.keys("Escape")

    # ---- two in a row from the same agent ------------------------------------------------------------------
    first, second = j.prefix + "-one.txt", j.prefix + "-two.txt"
    ask(TWO.format(first, second))
    j.require("the first of two", C.request(ui, "$ touch trials/" + first), ui.screen())
    ui.keys("1", "Enter")
    j.require("it runs", j.wait(lambda: os.path.exists(path(first)), UNDO + 20))
    j.require("the second is asked", j.wait(lambda: asked("Bash", second), 40), ui.screen())
    ui.show("the second, as it arrives")
    j.require("it is on the screen", C.request(ui, "$ touch trials/" + second), ui.screen())
    ui.keys("Enter")
    time.sleep(UNDO + 2)
    j.check("the answer to the first is not one to the second",
            not os.path.exists(path(second)) and result("Bash", second) is None, ui.screen())
    ui.keys("2", "Enter")
    got = answered("Bash", second)
    j.check("which has its own", got and got["error"] and not os.path.exists(path(second)), got)

    # ---- finished work --------------------------------------------------------------------------------------
    # Started only now: its line to read would be under the cursor before what is asked.
    done = j.prefix + "-work.txt"
    j.agent("maker", WORK.format(done), mode="acceptEdits",
            extra=("-w", j.prefix + "-maker", "--allowedTools", "Bash"))
    branch = "worktree-" + j.prefix + "-maker"
    j.require("the maker committed", j.wait(
        lambda: j.sandbox.git("log", "--format=%s", "main.." + branch).stdout.strip(), 120, 1))
    main = j.sandbox.head()
    # Finished work holds nobody up: it is not in Messages, which says where it is.
    j.check("Messages has no finished work, and names the window that has it",
            ui.sees("1 to review", timeout=60) and ui.lacks("↵ read the change", timeout=2), ui.screen())
    C.show(ui, "To review")
    j.require("its work is in To review, in three parts, with one line of keys",
              ui.card("ASKED", "DONE", "TO KNOW", "↵ read the change", "m merge"), ui.screen())
    at_every_size("finished work")
    ui.keys("2")
    time.sleep(1)
    j.check("a digit chooses nothing there, and says so",
            ui.sees("The digits are gone here") and "SUMMARY" not in ui.screen(), ui.screen())
    ui.keys("Enter")
    j.check("Enter reads its change, in the review window", ui.sees("Review", "first"), ui.screen())
    time.sleep(1)
    ui.keys("Escape")
    j.require("esc comes back to To review",
              j.wait(lambda: C.window(ui) == "To review", 10) and ui.card("m merge"), ui.screen())
    ui.keys("m")
    j.check("a merge opens the work first, and says so", ui.sees("SUMMARY", "press m again to merge it"),
            ui.screen())
    time.sleep(1)
    ui.keys("m")
    j.check("then it is asked again before it is done", ui.sees("merge " + branch + " into main?"),
            ui.screen())
    time.sleep(1)
    ui.keys("Escape")
    j.check("esc merges nothing", j.sandbox.head() == main)
    if C.window(ui) is None:
        ui.keys("Escape")
    C.show(ui, "To review")

    # ---- the same merge, to its end: its line leaves To review by the act of the person ----------------------
    j.require("the work is still to read", ui.card("m merge"), ui.screen())
    tip = j.sandbox.git("rev-parse", branch).stdout.strip()
    ui.keys("m")
    j.require("the work opens again", ui.sees("SUMMARY", "press m again to merge it"), ui.screen())
    time.sleep(1)
    ui.keys("m")
    j.require("it is asked again", ui.sees("merge " + branch + " into main?"), ui.screen())
    time.sleep(1)  # Keys are dropped for half a second after what opens by itself.
    ui.keys("y", pause=0)
    said, until = [], time.time() + 60
    while time.time() < until:  # Whatever it says on the way is read: it may stay a moment only.
        said.append(ui.screen())
        if len(said) > 1 and said[-1] == said[-2]:
            said.pop()
        if any("Merged " + branch + " into main" in shown for shown in said):
            until = min(until, time.time() + 8)  # The line leaves with the next reading of git.
        time.sleep(0.2)
    j.check("volee says that it merged it",
            any("Merged " + branch + " into main" in shown for shown in said), ui.screen())
    gone = next((shown for shown in said if "That request is gone" in shown), None)
    j.check("and never that the request is gone", gone is None, gone)
    j.check("main has the work", j.sandbox.head() != main and j.sandbox.git(
        "merge-base", "--is-ancestor", tip, "main").returncode == 0)
    ui.show("after the merge from To review")
    for _ in range(3):
        if ui.lacks("SUMMARY", timeout=2):
            break
        ui.keys("Escape", pause=1)
    C.show(ui, "To review")
    j.check("it is no more to merge there", ui.lacks("m merge"), ui.screen())
    C.show(ui, "Messages")

    # ---- between agents ----------------------------------------------------------------------------------------
    ask(SEND.format(other.name))
    j.require("the agent wrote to the other one", j.wait(lambda: result("SendMessage", "HELLO-FRUIT"), 90, 1))
    ui.keys("Tab")
    j.require("tab shows the step, with the words its author gave",
              ui.sees("The fruit is chosen", timeout=20), ui.screen())
    to_other = " → " + other.name
    j.check("and its message is not under it yet", to_other not in ui.screen(), ui.screen())
    ui.keys("Enter")
    j.require("Enter unfolds it", ui.sees("HELLO-FRUIT", to_other), ui.screen())
    ui.keys("Down", "Enter")
    j.require("Enter again opens the conversation, in the window", ui.sees("⇄", "Messages"), ui.screen())
    at_every_size("a conversation")
    words = "NOTED-" + j.prefix
    ui.keys("l", "i")
    ui.type(words)
    ui.keys("Enter")
    j.check("i writes to the agent chosen with l, which has the message",
            j.wait(lambda: words in str(other.transcript()), 60, 1), ui.screen())
    j.check("and the other one does not", words not in str(agent.transcript()))
    ui.keys("Escape")
    j.check("esc comes back to the story", ui.sees("The fruit is chosen", timeout=5), ui.screen())
    ui.keys("Tab")

    # ---- leaving volee while an answer waits ---------------------------------------------------------------------
    ask(ASK.format("Which cake?", "single choice"))
    j.require("a last question", C.request(ui, "Which cake?", "3 Cherry"), ui.screen())
    ui.keys("3")
    pressed = time.time()
    ui.keys("Enter", "q", pause=1)  # A `q` right after the one that closed a window does nothing.
    ui.keys("q", pause=0)
    j.check("q quits, before the answer would have left", ui.sees("volee-ended 0", timeout=4)
            and time.time() - pressed < UNDO, ui.screen())
    got = answered("AskUserQuestion", "Which cake?", 10)
    j.check("the answer that waited left with it", got and "Cherry" in got["result"], got)


if __name__ == "__main__":
    J.main("messages-screen", run, sandbox="gamma", description=__doc__)
