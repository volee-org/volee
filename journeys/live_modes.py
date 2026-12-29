"""The two modes of a conversation: Enter reads, `i` writes, `ctrl+q` stops writing, then closes.

A real haiku session, and volee at the keyboard. Enter opens the conversation in a window, in
NORMAL: a text typed in one go, a paste, a ctrl+c and letters one by one reach nobody. `i`, then
a burst with no pause: all of it is the agent's, once. The same when `i` opens the conversation
from the list and the text does not wait for its screen. Then the history, up by keys and by the
wheel, and `i` that goes back to the end; `f`, which volee remembers; the next agent with `]`;
the whole screen by itself at 80x24; and the way back. In the second one the terminal volee holds
is asked its size, while the person changes the size of theirs; then `claude attach` ends under a
sentence: what follows stays a text, and Enter opens the agent again. What the agent received is read in its
transcript, turn by turn, whole: a stray letter in its prompt would be in the next turn. Last, an
agent asks a question before a work of twenty seconds: answered in its conversation, then left, it
works to the end; and `esc`, while the person writes, interrupts it, as the frame says.

In `live-modes` the agent is in a tmux pane; in `live-modes-nomux` it is a background session,
which volee, in no multiplexer, shows in a terminal of its own.

    python3 journeys/live_modes.py
    python3 journeys/live_modes_nomux.py
"""
import json
import os
import re
import signal
import time

import common as C
import journey as J
import livekit as K
import mousekit as M
import nomux as N
import ours

# It starts with a letter that commands nothing: the first letter of a text is a key like any
# other, volee cannot know yet that more follows.
STRAY = "Zebras quit and jump in: find nine diffs."
ROWS = 150
COUNT = ("Reply with exactly {0} lines and nothing else, no tool: line N is the word row, a space, "
         "and the number N, from row 1 to row {0}. Do not skip any.").format(ROWS)


# What the frame says while the person writes and the agent works.
ESC_SAYS = "esc interrupts the agent"
# A question, then a work of about twenty seconds.
WORK = "echo begun; sleep 20; echo over"
ASKS = ("Use the AskUserQuestion tool exactly once, with one question \"Which fruit?\" (header "
        "\"Fruit\"), single choice, and exactly these three options: Apple, Banana, Cherry. Once it "
        "is answered, whatever the answer, use the Bash tool to run exactly this command, once, in "
        "the foreground: " + WORK + " . Then reply with the single word finished.")
AGAIN = "Use the Bash tool to run exactly this command, once, in the foreground: " + WORK


def background(j, label, prompt="Reply with exactly one word: ok. Use no tool.", allow=None):
    """A session of Claude Code's background, as an agent of the journey."""
    name = j.prefix + "-" + label
    done = j.run([os.path.join(j.workdir, "bin", "claude"), "--bg", "--model", j.model,
                  "--name", name, "--permission-mode", "manual", "--setting-sources",
                  "project,local", "--settings", j.hook_settings()]
                 + (["--allowedTools", allow] if allow else []) + ["--", prompt],
                 cwd=j.sandbox.path)
    j.require("claude --bg starts " + name, done.returncode == 0, done.stdout + done.stderr)
    found = j.wait(lambda: N.find_session(j, name, j.sandbox.path), 90, 1)
    j.require("Claude Code lists it", found)
    N.adopt_id(j, found)
    if not allow:
        j.require("it rests", N.resting(j, name))
    return J.Agent(j, name, found["sessionId"], None)


def rests(j, agent):
    return K.rest(j, agent) if agent.pane else N.resting(j, agent.name)


def body(ui):
    """What is in sight of the agent: the screen without the title and the bottom line."""
    return "\n".join(ui.screen().splitlines()[3:-1])


def rows(ui):
    """The numbers of the agent's lines in sight. Only them: volee moves behind the window."""
    return [int(n) for n in re.findall(r"^(?:.*?║)?  row (\d+) *(?:║.*)?$", ui.screen(), re.M)]


def inside(cols, rows):
    """The room of the agent in its window: 95 % of the screen over the bottom line, without
    the frame."""
    return cols * 95 // 100 - 2, (rows - 1) * 95 // 100 - 2


def follows(j, ui, agent):
    """The terminal volee holds has the size of the window, then of the whole screen, while the
    person changes the size of theirs: in both modes, and what is typed after is whole."""
    session = {"sessionId": agent.session_id}

    def has(what, wanted):
        now = j.wait(lambda: N.attached_size(j, session) == wanted, 10)
        j.check("the agent's own terminal is {}x{}, {}".format(wanted[0], wanted[1], what), now,
                (N.attached_size(j, session), N.attach_report(j, session)))

    has("the inside of its window at 150x44", inside(150, 44))
    for cols, rows in ((190, 50), (100, 30)):
        size = "{}x{}".format(cols, rows)
        K.tmux_window_size(j, ui, cols, rows)
        has("the inside of its window at " + size, inside(cols, rows))
        ui.keys("f")
        has("the whole screen after f at " + size, (cols, rows - 2))
        ui.show("the whole screen, " + size)
        ui.keys("f")
        has("the window again after f at " + size, inside(cols, rows))
        ui.show("the window, " + size)
    j.require("i writes at 100x30", N.write(ui, agent.name))
    text = "Reply OK only, no tools. Typed around a new size"
    ui.type(text[:24])
    K.tmux_window_size(j, ui, 150, 44)
    has("the window at 150x44 again, while writing", inside(150, 44))
    ui.type(text[24:])
    ui.keys("Enter")
    j.check("a text typed around the change reaches the agent whole", K.submitted(j, agent, text),
            agent.prompts()[-2:])
    j.require("the agent answers", rests(j, agent))
    ui.keys("ctrl+q")
    j.require("NORMAL after it", N.opened(ui, agent.name, 5))
    return text


def cut(j, ui, agent):
    """The program that shows the agent ends in the middle of a sentence, the agent goes on: what
    is typed stays a text, whatever the pause, and Enter opens the same agent again after `esc`."""
    name, before = agent.name, len(agent.prompts())
    j.require("i writes the start of a sentence", N.write(ui, name))
    ui.type("Look at the total first, ")
    j.require("the agent has it", ui.sees("Look at the total first,", timeout=10))
    session = {"sessionId": agent.session_id}
    found = [ours.known(pid, j.workdir) for pid, _ in N.attach_processes(session)]
    j.require("the `claude attach` of this run is found", any(found), found)
    for process in filter(None, found):
        ours.send(process, signal.SIGTERM)
    j.require("volee says that it ended", ui.sees("the program ended", "nothing you type is sent",
                                                  "What you type now is not sent", timeout=20),
              ui.screen())
    time.sleep(4)
    rest = "then quit and delete the old one"
    for letter in rest:
        ui.type(letter, pause=0.05)
    time.sleep(3)
    ui.keys("Enter", "d", "Enter", "q")
    shown = r"{} *║.*\n.*║  d *║.*\n.*║  q *║".format(re.escape(rest))
    j.check("after a pause too, letters and Enter are a text, that is not sent",
            ui.sees("Not sent, select it to copy it:") and re.search(shown, ui.screen()), ui.screen())
    ui.show("cut under a sentence")
    j.check("nothing acted: the agent goes on, and got no other turn",
            N.session_alive(j, name) and len(agent.prompts()) == before, agent.prompts()[before:])
    j.check("volee says how to open it again", ui.sees("esc closes, then ↵ opens it again"),
            ui.screen()[-300:])
    ui.keys("Escape", pause=0)
    j.check("esc, once, gives the list back",
            ui.lacks("the program ended", timeout=3) and C.up(ui))
    time.sleep(1)
    ui.keys("Enter")
    j.require("Enter opens it again, in NORMAL", N.opened(ui, name, 30))
    j.require("i writes to it once more", N.write(ui, name))
    ui.keys("ctrl+u")  # What the agent kept of the sentence, if it did.
    text = "Reply OK only, no tools. After the cut"
    ui.type(text)
    ui.keys("Enter")
    j.check("and it gets what is typed, nothing of what was not sent",
            j.wait(lambda: agent.prompts()[before:] == [text], 30), agent.prompts()[before:])
    j.require("the agent answers", rests(j, agent))
    ui.keys("ctrl+q")
    j.require("NORMAL after it", N.opened(ui, name, 5))
    return text


def answers_and_leaves(j, ui, nomux):
    """The person answers a question in the conversation itself, then goes back to volee: the turn
    of the agent goes to its end. While they write, `esc` is the agent's: it cuts its turn, and
    the frame of the window said so."""
    agent = (background(j, "asks", ASKS, "Bash") if nomux
             else K.start_agent(j, "asks", prompt=ASKS, allow="Bash"))
    name = agent.name

    def ran():
        # A call with an argument that the tool has not is refused before it runs, and made again.
        return [c for c in agent.tool_calls("Bash") if "InputValidationError" not in (c["result"] or "")]

    def cut_short():
        return "Request interrupted by user" in json.dumps(agent.transcript())

    j.require("volee lists the one that asks", ui.sees(name, timeout=60), ui.screen())
    j.require("its conversation opens on its question", K.open_view(j, ui, agent)
              and ui.sees("Which fruit?", "Banana", timeout=90), ui.screen())
    j.require("i, to answer there", N.write(ui, name), ui.screen())
    ui.show("a question, in the conversation")
    ui.keys("Down", "Enter")
    asked = j.wait(lambda: next((c for c in agent.tool_calls("AskUserQuestion") if c["result"]), None), 30)
    j.require("the agent has the answer, Banana", asked and "Banana" in asked["result"]
              and not asked["error"], asked)
    j.check("ctrl+q, then ctrl+q again, give volee back", N.leave(ui, name), ui.screen())
    j.check("the turn was not over when the person left", not any(c["result"] for c in ran()), ran())
    done = j.wait(lambda: next((c for c in ran() if c["result"]), None), 120, 1)
    j.require("the work it does then goes to its end", done and "over" in done["result"]
              and not done["error"], ran())
    j.check("its turn too, and nothing interrupted it", rests(j, agent) and not cut_short(),
            agent.transcript()[-3:])

    # ---- esc, while the person writes ----------------------------------------------------------
    before = len(ran())
    j.require("the conversation opens again", K.open_view(j, ui, agent), ui.screen())
    j.require("i writes to it", N.write(ui, name))
    ui.type(AGAIN, pause=1)
    ui.keys("Enter")
    j.require("it runs its command again", j.wait(lambda: len(ran()) > before, 60), ui.screen())
    j.check("the frame says that esc interrupts it", ui.sees(ESC_SAYS, timeout=5), ui.screen())
    ui.show("writing, while the agent works")
    time.sleep(1)
    ui.keys("Escape")
    j.check("esc does interrupt it", j.wait(cut_short, 20), ran()[-1:])
    j.check("and the person still writes to it", N.mode(ui, name) == "INSERT", ui.screen())
    j.check("ctrl+q, twice, gives the list back again", N.leave(ui, name), ui.screen())


def run(j, nomux=False):
    j.require("the journey's daemon starts", j.start_daemon())
    if nomux:
        agent, other = background(j, "talk"), None
        ui = N.interface(j, cols=150, rows=44)
        N.check_no_multiplexer(j)
    else:
        agent, other = K.start_agent(j, "talk"), K.start_agent(j, "other")
        j.require("both sessions rest", K.rest(j, agent) and K.rest(j, other))
        ui = j.interface(cols=150, rows=44)
    j.require("volee lists the agent", ui.sees(agent.name, timeout=60))
    name = agent.name

    def burst(*keys):
        """These keys in one write, as fast as a terminal can send them."""
        j.tmux("send-keys", "-t", ui.window, *keys)

    before = len(agent.prompts())

    # ---- NORMAL: nothing reaches the agent ------------------------------------------------
    j.require("Enter opens the conversation, in NORMAL", K.open_view(j, ui, agent))
    j.require("the agent's screen is there", ui.sees("❯", timeout=30))
    ui.show("NORMAL")
    j.check("in a window, with volee behind it", "╔═" in ui.screen() and ui.sees(" VOLEE "))
    ui.type(STRAY)
    j.check("a text typed in one go goes to nobody, and volee says so",
            N.mode(ui, name) == "NORMAL" and ui.sees("went to nobody", timeout=2),
            ui.screen()[-300:])
    time.sleep(1)
    K.paste(ui, "pasted line one\npasted line two\n")
    j.check("a paste too", N.mode(ui, name) == "NORMAL"
            and ui.sees("that paste went to nobody", timeout=2), ui.screen()[-300:])
    ui.keys("ctrl+c")
    j.check("ctrl+c does nothing, and volee says what does",
            N.mode(ui, name) == "NORMAL" and ui.sees("ctrl+c interrupts the agent in INSERT", timeout=3),
            ui.screen()[-300:])
    time.sleep(1)
    ui.keys("x", "Z", "Enter", pause=1)
    j.check("still in NORMAL after other keys", N.mode(ui, name) == "NORMAL")
    ui.keys("?")
    j.check("? lists the keys of both modes", ui.sees("NORMAL: THE KEYS ARE VOLEE'S",
                                                      "INSERT: EVERY KEY GOES TO THE AGENT"))
    ui.keys("Escape")
    j.check("esc closes the list only", ui.lacks("THE KEYS ARE VOLEE'S")
            and N.mode(ui, name) == "NORMAL")

    # ---- INSERT: all of it reaches the agent ----------------------------------------------
    j.require("i goes to INSERT", N.write(ui, name))
    first = "Reply OK only, no tools. " + " ".join("w{:02}".format(n) for n in range(40)) + " end"
    burst("-l", first)
    time.sleep(1)
    ui.show("INSERT, a burst")
    ui.keys("Enter")
    j.check("a burst reaches the agent whole, and nothing of what came before it",
            K.submitted(j, agent, first), agent.prompts()[before:])
    j.check("in one turn", len(agent.prompts()) == before + 1, agent.prompts()[before:])
    j.require("the agent answers", rests(j, agent))
    ui.keys("ctrl+q")
    j.require("ctrl+q goes back to NORMAL, and the conversation is still there",
              N.opened(ui, name, 5))
    ui.keys("ctrl+q")
    j.require("once more, it closes", N.closed(ui, name) and C.up(ui))

    # ---- i from the list, and what does not wait --------------------------------------------
    second = "Reply OK only, no tools. Typed before the screen was there"
    ui.keys("i", pause=0)
    burst("-l", second)
    j.check("i opens it in INSERT", j.wait(lambda: N.mode(ui, name) == "INSERT", 20, 0.2))
    time.sleep(3)
    ui.keys("Enter")
    j.check("what was typed at once after i is the agent's, whole",
            K.submitted(j, agent, second), agent.prompts()[before:])
    j.require("the agent answers", rests(j, agent))

    # ---- the history ------------------------------------------------------------------------
    ui.type(COUNT)
    ui.keys("Enter")
    j.require("the agent is asked for {} lines".format(ROWS), K.submitted(j, agent, COUNT))
    j.require("it answers", rests(j, agent))
    last = "row {}".format(ROWS)
    j.require("the end of its answer is in sight", j.wait(lambda: last in body(ui), 20),
              ui.screen()[-1500:])
    ui.keys("ctrl+q")
    j.require("NORMAL again", N.opened(ui, name, 5))
    for _ in range(3):
        ui.keys("ctrl+u")
    ui.show("three half screens up")
    none = "has no history of it to show" in ui.screen() or "no history" in ui.screen()
    moved = last not in body(ui)
    j.say("history: " + ("volee says there is none" if none else "it moved" if moved else "neither"))
    j.check("ctrl+u goes up in what it wrote, or volee says why it cannot", moved or none,
            ui.screen()[-1500:])
    if moved:
        # Claude Code itself, asked with no volee, ignores the first turn of the wheel the other way
        # for about a second and a half after the last one.
        time.sleep(2)
        up = rows(ui)
        ui.keys("j", pause=0.8)
        down = rows(ui)
        j.check("j goes down one line", up and down == [n + 1 for n in up], (up, down))
        time.sleep(2)
        ui.keys("k", pause=0.8)
        j.check("k comes back to the same lines", rows(ui) == up, (up, rows(ui)))
        middle = body(ui)
        M.send(ui, M.report(64, (70, 20)) * 3)
        j.check("the wheel goes up too", j.wait(lambda: body(ui) != middle, 5))
        j.check("without a change of mode", N.mode(ui, name) == "NORMAL")
        j.require("i writes", N.write(ui, name))
        j.check("and goes back to the end", j.wait(lambda: last in body(ui), 10), ui.screen()[-1500:])
        ui.keys("ctrl+q")
        j.require("NORMAL once more", N.opened(ui, name, 5))

    # ---- the whole screen ---------------------------------------------------------------------
    ui.keys("f")
    j.check("f gives it the whole screen", j.wait(lambda: "╔═" not in ui.screen(), 5)
            and N.mode(ui, name) == "NORMAL", ui.screen()[:300])
    ui.show("the whole screen")
    ui.keys("Escape")
    j.check("esc closes it", N.closed(ui, name))
    j.require("Enter opens it again", K.open_view(j, ui, agent))
    j.check("on the whole screen: volee remembers", "╔═" not in ui.screen())
    ui.keys("f")
    j.check("f gives the window back", ui.sees("╔═", timeout=5))

    # ---- the next agent -----------------------------------------------------------------------
    if other:
        ui.keys("]")
        j.check("] opens the next agent, in NORMAL", N.opened(ui, other.name, 20), ui.screen()[:300])
        j.require("i writes to it", N.write(ui, other.name))
        text = "Reply OK only, no tools. For the other one"
        ui.type(text)
        ui.keys("Enter")
        j.check("what is typed is its own", K.submitted(j, other, text), other.prompts())
        j.check("and not the first one's", text not in agent.prompts())
        ui.keys("ctrl+q")
        j.require("NORMAL", N.opened(ui, other.name, 5))
        time.sleep(0.5)
        ui.keys("[")
        j.check("[ goes back to the first", N.opened(ui, name, 20), ui.screen()[:300])

    # ---- other sizes: a terminal of volee's own follows, a tmux pane is never resized ------------
    asked = [first, second, COUNT] + ([follows(j, ui, agent)] if nomux else [])
    if nomux:
        # ---- the program that shows the agent ends under a sentence --------------------------------
        asked.append(cut(j, ui, agent))

    # ---- a small screen -------------------------------------------------------------------------
    K.tmux_window_size(j, ui, 80, 24)
    j.check("at 80x24 it has the whole screen by itself",
            j.wait(lambda: "╔═" not in ui.screen() and N.mode(ui, name) == "NORMAL", 10), ui.screen())
    j.check("the agent's whole prompt is there, its last line too", j.wait(
        lambda: re.search(r"❯.*\n─{20,}.*\n.*manual mode on", ui.screen()), 10), ui.screen())
    ui.show("80x24")
    if nomux:
        j.check("the agent's own terminal is 80x22 then", j.wait(
            lambda: N.attached_size(j, {"sessionId": agent.session_id}) == (80, 22), 10),
            N.attached_size(j, {"sessionId": agent.session_id}))
    j.require("i writes there too", N.write(ui, name))
    small = "Reply OK only, no tools. On a small screen"
    ui.type(small)
    ui.keys("Enter")
    j.check("and it reaches the agent: nothing else ever did", K.submitted(j, agent, small)
            and agent.prompts()[before:] == asked + [small], agent.prompts()[before:])
    j.require("the agent answers", rests(j, agent))

    # ---- the way back ------------------------------------------------------------------------------
    j.check("ctrl+q, twice, gives the list back", N.leave(ui, name) and C.up(ui))
    K.tmux_window_size(j, ui, 150, 44)
    answers_and_leaves(j, ui, nomux)
    j.check("the agent goes on", N.session_alive(j, name) if nomux else agent.listed() is not None)
    j.check("q quits", C.quits(ui))


def main():
    J.main("live-modes", run, sandbox="alpha", description=__doc__)


if __name__ == "__main__":
    main()
