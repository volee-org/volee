"""What waits for you, over the live view: the red badge, and where every key goes.

Two real haiku sessions. The person writes to the first one, in INSERT, when the second asks
for a permission, then a question. The badge says who; `ctrl+q` then `n`, or a click on the
badge, opens the request over the conversation, it is answered there, and the conversation is
back in the mode it was in. Keys are sent
in bursts with no pause around the opening and the closing: what the first agent received is
read in its own prompt, never in volee; what the second was answered, in its transcript.

    python3 journeys/requests_over_view.py
"""
import os
import time

import common as C
import journey as J
import livekit as K
import mousekit as M
import nomux as N
from live_view import prompt_line

COMMAND = ("Use the Bash tool to run exactly this command, once: touch trials/{} . "
           "Do nothing else, whatever the result.")
CHOICE = ("Use the AskUserQuestion tool exactly once, with one question \"Which fruit?\" "
          "(header \"Fruit\"), single choice, and exactly these three options: Apple, "
          "Banana, Cherry. Do nothing else, whatever the answer.")


def run(j):
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.require("the journey's daemon starts", j.start_daemon())
    talk = K.start_agent(j, "talk")
    asker = K.start_agent(j, "asker")
    j.require("both sessions rest at their prompt", K.rest(j, talk) and K.rest(j, asker))
    ui = j.interface()
    K.tmux_window_size(j, ui, 100, 30)
    j.require("volee lists both", ui.sees(talk.name, asker.name, timeout=40))
    j.require("the first is written to", K.talk_to(j, ui, talk))
    j.check("nothing waits: no badge", "FOR YOU" not in ui.screen())

    def burst(*keys):
        """These keys in one write, as fast as a terminal can send them."""
        j.tmux("send-keys", "-t", ui.window, *keys)

    def prompt():
        return (prompt_line(talk) or "").replace("❯", "", 1).strip()

    def ask(text):
        asker.pane.type(text, pause=1)
        asker.pane.keys("Enter")

    def call(tool, needle):
        return next((c for c in asker.tool_calls(tool) if needle in str(c["input"])), None)

    def answered(tool, needle):
        return j.wait(lambda: (call(tool, needle) or {}).get("result") is not None
                      and call(tool, needle), 40)

    # ---- a permission ----------------------------------------------------------------
    name = j.prefix + "-badge.txt"
    ask(COMMAND.format(name))
    j.require("the badge says who asks and what",
              ui.sees("● 1 FOR YOU", "ctrl+q n opens", asker.name + ": permission", timeout=60),
              ui.screen()[-300:])
    ui.show("the badge")
    j.check("the first agent's screen is still there", N.mode(ui, talk.name) == "INSERT" and ui.sees("❯"))
    burst("a", "b", "c", "C-q", "n", "x", "x", "x")
    j.require("ctrl+q then n opens the request over the conversation",
              ui.sees("touch trials/" + name, "1 Allow", "FOR YOU"))
    ui.show("the permission")
    time.sleep(1)
    j.check("what was typed before ctrl+q is the agent's, what follows is not",
            prompt() == "abc", prompt())
    j.check("nothing was decided by those keys",
            (call("Bash", name) or {}).get("result") is None)
    ui.keys("1")
    j.check("a digit alone allows nothing", ui.sees("Send", timeout=3)
            and (call("Bash", name) or {}).get("result") is None, ui.screen())
    ui.keys("Enter")
    j.check("the answer waits, over the conversation too", ui.sees("u undo", timeout=2), ui.screen())
    j.check("the window says that it leaves",
            ui.sees("Your answer to {} leaves".format(asker.name), timeout=2), ui.screen())
    result = answered("Bash", name)
    j.check("Enter allows it, and the command ran", result and not result["error"]
            and j.wait(lambda: os.path.exists(os.path.join(j.sandbox.trials, name)), 10),
            result and result["result"][:120])
    j.check("then that the agent has it",
            ui.sees("{} has your answer".format(asker.name), "It arrived.", timeout=10)
            and "Your answer to" not in ui.screen(), ui.screen())
    ui.show("the agent has the answer")
    ui.keys("Enter")  # The window never closes by itself.
    j.check("Enter closes the window, the badge left, same conversation, in NORMAL as it was",
            N.opened(ui, talk.name, 10) and "FOR YOU" not in ui.screen())
    j.check("none of these keys reached the first agent", prompt() == "abc", prompt())
    j.require("i writes to it again", N.write(ui, talk.name))
    ui.type("def")
    j.check("the keys are its own again", j.wait(lambda: prompt() == "abcdef", 5), prompt())

    # ---- a question, on a small screen -------------------------------------------------
    K.tmux_window_size(j, ui, 80, 24)
    j.require("the second agent rests", K.rest(j, asker))
    ask(CHOICE)
    # The keys of the conversation are on that line too: 80 columns cut the rest of the badge.
    j.require("the badge says who asks", ui.sees("● 1 FOR YOU", asker.name[:10], timeout=60),
              ui.screen())
    column, row = M.find(ui, "● 1 FOR YOU")
    M.click(ui, (column + 3, row))
    j.require("a click on the badge, in INSERT, shows its choices",
              ui.sees("Which fruit?", "Apple", "Cherry"))
    ui.show("the question")
    j.require("read, then Banana is chosen", C.pick(ui, "2"), ui.screen())
    burst("Enter", "Enter", "Enter")
    result = answered("AskUserQuestion", "Which fruit?")
    j.check("the agent got the answer chosen, Banana", result and "Banana" in result["result"]
            and "Apple" not in result["result"], result and result["result"][:160])
    time.sleep(1)
    j.check("the Enter too many sent nothing to the first agent",
            prompt() == "abcdef" and not talk.prompts(), (prompt(), talk.prompts()))

    j.check("the first agent's conversation is back in INSERT, as it was",
            j.wait(lambda: N.mode(ui, talk.name) == "INSERT", 5))

    # ---- a request answered elsewhere while its window is open -------------------------
    j.require("the second agent rests again", K.rest(j, asker))
    ask(CHOICE.replace("Which fruit?", "Which snack?"))
    j.require("a third request", ui.sees("● 1 FOR YOU", timeout=60))
    ui.keys("ctrl+q", "n")
    j.require("its window is open", ui.sees("Which snack?", "Cherry"))
    j.require("and its terminal shows it too", asker.pane.sees("Which snack?", "enter to select"))
    asker.pane.keys("Down", "Enter")
    j.check("answered in the agent's terminal, the window stays and says so",
            ui.sees("That request is gone", "Nothing waits for you", timeout=30))
    ui.show("a request that is gone")
    burst("1", "Enter", "g")
    time.sleep(1)
    j.check("and the keys of the answer went nowhere",
            prompt() == "abcdef" and not talk.prompts(), (prompt(), talk.prompts()))
    ui.keys("Escape")
    j.require("esc closes it, and i writes again", N.write(ui, talk.name))
    ui.type("ghi")
    j.check("the keys are the agent's", j.wait(lambda: prompt() == "abcdefghi", 5), prompt())
    j.check("ctrl+q, twice, goes back to volee", N.leave(ui, talk.name) and C.up(ui))
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("requests-over-view", run, sandbox="gamma", description=__doc__)
