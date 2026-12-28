"""Live view: Enter on an agent shows its screen in volee; after `i`, what you type goes to it.

A real haiku session runs in a tmux window (or, in `live-view-rex`, in a Rex session) and
volee in another. Enter opens the agent's screen; text, Enter, Backspace, the arrows, Tab,
Shift+Tab, Ctrl+C, Esc, a paste and Ctrl+Space are typed in volee and must reach the agent:
proved by its transcript, by what the pane itself shows (read from the multiplexer, not from
volee) and by the bytes an editor Claude Code started received. Ctrl+Q goes back to NORMAL, and
once more to volee. Then a
pane bigger and smaller than the view, and an agent that leaves while it is viewed: GONE
when its pane closes, LEFT when a shell stays, and no key reaches that shell. Left while it was
written to, what is typed stays a text in the window until esc or ctrl+q.

    python3 journeys/live_view.py
    python3 journeys/live_view_rex.py
"""
import os
import re
import time

import common as C
import journey as J
import livekit as K
import mousekit as M
import nomux as N

ESSAY = ("Use the Bash tool to run exactly this command, once: "
         "python3 -c 'import time; time.sleep(60)' . Then say done.")


def agent_screen(agent):
    """What the agent's own pane shows, read from the multiplexer, not through volee."""
    return agent.pane.screen()


def prompt_line(agent):
    """The last line of the agent's screen that starts with its prompt mark."""
    lines = agent_screen(agent).splitlines()
    rules = [at for at, line in enumerate(lines) if line.startswith("──")]
    # The input box is between the last two rules; fall back to the last prompt mark.
    box = lines[rules[-2] + 1:rules[-1]] if len(rules) >= 2 else lines
    marks = [line.rstrip() for line in box if line.startswith("❯")]
    return marks[-1] if marks else None


def run(j, rex=False):
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.require("the journey's daemon starts", j.start_daemon())
    editor, base = K.make_editor(j, "ed")
    agent = K.start_agent(j, "view", rex=rex, editor=editor, allow="Bash(python3:*)")
    j.require("the session rests at its prompt", K.rest(j, agent))
    ui = K.start_ui(j, rex)
    j.require("volee lists the agent", ui.sees(agent.name, timeout=40))

    # ---- opening ----------------------------------------------------------------------
    j.require("Enter opens its live view", K.open_view(j, ui, agent))
    j.check("in NORMAL, and it says how to write and how to go",
            ui.sees("i write", "esc back to volee", "your keys are volee's"), ui.screen())
    # A Rex window is 80 columns wide here: the title has no room for it.
    j.check("the title says where the agent runs", rex or ui.sees("·  in tmux"), ui.screen()[:400])
    j.check("it shows the agent's own screen", ui.sees("Claude Code", "❯"))
    j.require("i goes to INSERT, and the keys go to the agent",
              N.write(ui, agent.name) and ui.sees("every key goes to it", "ctrl+q stop writing",
                                                   "ctrl+q again closes"), ui.screen())

    # ---- text, Enter -----------------------------------------------------------------
    first = "Reply OK only, no tools. Tag alpha"
    ui.type(first)
    j.check("typed text reaches the agent's prompt, before Enter",
            j.wait(lambda: first in agent_screen(agent), 10))
    j.check("and no turn started yet", first not in agent.prompts())
    ui.keys("Enter")
    j.check("Enter submits it: it is a turn in the agent's transcript",
            K.submitted(j, agent, first))
    j.require("the agent answers", K.rest(j, agent))

    # ---- Backspace, Left, Right ---------------------------------------------------------
    ui.type("Reply OK only, no tools. Tag ac")
    ui.keys("Left")
    ui.type("b")
    ui.keys("Right")
    ui.type("dx")
    ui.keys("Backspace")
    second = "Reply OK only, no tools. Tag abcd"
    j.check("Left, Right and Backspace edit the prompt (agent's pane)",
            j.wait(lambda: second in agent_screen(agent) and "abcdx" not in agent_screen(agent), 10))
    ui.keys("Enter")
    j.check("the edited line is the turn: Left, Right and Backspace reached it",
            K.submitted(j, agent, second))
    j.require("the agent answers", K.rest(j, agent))

    # ---- Up, Down ----------------------------------------------------------------------
    ui.keys("Up", "Up", "Down")
    j.check("Up and Down walk the history: the second line is back (agent's pane)",
            j.wait(lambda: second in agent_screen(agent), 10))
    ui.keys("Enter")
    j.check("and Enter sends it again: two turns with that text",
            j.wait(lambda: agent.prompts().count(second) == 2, 30), agent.prompts()[-3:])
    j.require("the agent answers", K.rest(j, agent))

    # ---- Ctrl+C ------------------------------------------------------------------------
    ui.type("discard me")
    j.check("text waits in the prompt", j.wait(lambda: "discard me" in agent_screen(agent), 10))
    ui.keys("ctrl+c")
    j.check("Ctrl+C clears it in the agent (agent's pane), and volee stays in the view",
            j.wait(lambda: "discard me" not in agent_screen(agent), 10)
            and ui.sees("every key goes to it"))
    third = "Reply OK only, no tools. Tag kept"
    ui.type(third)
    ui.keys("Enter")
    j.check("the next turn is only what was typed after it",
            K.submitted(j, agent, third)
            and not any("discard" in text for text in agent.prompts()))
    j.require("the agent answers", K.rest(j, agent))

    # ---- Tab, Shift+Tab ------------------------------------------------------------------
    ui.type("/mode")
    ui.keys("Tab")
    j.check("Tab completes the slash command (agent's pane)",
            j.wait(lambda: re.search(r"/model\s+\[model\]", agent_screen(agent)), 10), agent_screen(agent)[-700:])
    for _ in range(3):
        ui.keys("ctrl+u")
        # What may stay after "❯" is Claude Code's own suggestion for the next prompt.
        if j.wait(lambda: "/mode" not in (prompt_line(agent) or "/mode"), 3):
            break
    j.check("Ctrl+U empties the line again (agent's pane)",
            "/mode" not in (prompt_line(agent) or "/mode"), prompt_line(agent))
    ui.keys("shift+Tab")
    j.check("Shift+Tab changes the permission mode (agent's pane)",
            j.wait(lambda: "accept edits on" in agent_screen(agent), 10))

    # ---- a paste of three lines ------------------------------------------------------------
    pasted = "Reply OK only, no tools. Lines:\nline two\nline three"
    K.paste(ui, pasted)
    j.check("a paste of three lines arrives in one piece (agent's pane)",
            j.wait(lambda: "line three" in agent_screen(agent) or "Pasted text" in agent_screen(agent), 10))
    ui.keys("Enter")
    j.check("and is one turn, line breaks kept (transcript)", K.submitted(j, agent, pasted))
    j.require("the agent answers", K.rest(j, agent))

    # ---- Ctrl+Space ----------------------------------------------------------------------
    ui.keys("ctrl+g")
    j.require("Ctrl+G opens the agent's external editor",
              j.wait(lambda: os.path.exists(base + ".started"), 20))
    ui.keys("ctrl+Space")
    ui.type("q")
    got = j.wait(lambda: J.read_text(base + ".bytes"), 20)
    j.check("Ctrl+Space reaches the agent: its editor received a NUL byte",
            got is not None and got.startswith("00"), got)
    j.check("and the byte after it", got == "0071", got)

    # ---- Esc -------------------------------------------------------------------------------
    j.require("the agent is back at its prompt", j.wait(lambda: "❯" in agent_screen(agent), 20))
    ui.type(ESSAY)
    ui.keys("Enter")

    def sleeping():
        return next((call for call in agent.tool_calls("Bash") if "time.sleep(60)" in str(call["input"])), None)
    j.require("the agent runs a long command", j.wait(lambda: (sleeping() or {}).get("result") is None
                                                       and sleeping(), 60))
    def interrupted():
        call = sleeping()
        return bool(call) and call["result"] is not None and call["error"]

    # The person's own Claude Code may be in vim mode, where the first Esc leaves INSERT
    # and the second interrupts: press again only when the first did not.
    ui.keys("Escape")
    j.wait(interrupted, 4)
    presses = 1
    if not interrupted():
        ui.keys("Escape")
        presses = 2
    j.check("Esc interrupts it: the tool's result in the transcript says the person did "
            "({} press)".format(presses),
            j.wait(interrupted, 30), (sleeping() or {}).get("result"))
    j.check("the view is still open: Esc went to the agent", ui.sees("every key goes to it"))
    j.require("the agent rests", K.rest(j, agent))
    if presses == 2:
        # Vim mode: the first Esc left INSERT and the agent stays in NORMAL after the
        # interruption. `i`, typed in volee, goes back to INSERT.
        ui.keys("i")
        j.check("i, typed in volee, puts the agent's vim prompt back in INSERT (agent's pane)",
                j.wait(lambda: "-- INSERT --" in agent_screen(agent), 10))

    # ---- the way back --------------------------------------------------------------------------
    ui.keys("ctrl+q")
    j.check("Ctrl+Q goes back to NORMAL", N.opened(ui, agent.name, 5))
    ui.keys("ctrl+q")
    j.check("once more, it comes back to volee",
            N.closed(ui, agent.name) and C.up(ui) and ui.sees(agent.name[:12]))
    j.check("and the agent was not ended by it", agent.listed() is not None)
    ui.keys("Enter")
    j.check("Enter opens the view again, in NORMAL", N.opened(ui, agent.name))
    ui.keys("ctrl+q")

    # ---- a pane bigger and smaller than the view --------------------------------------------------
    sizes(j, rex, ui, agent)

    # ---- the agent leaves ------------------------------------------------------------------------------
    leaves(j, rex, ui, shell=False)
    leaves(j, rex, ui, shell=True)
    leaves(j, rex, ui, shell=False, written=False)
    j.check("q quits", C.quits(ui))


def sizes(j, rex, ui, agent):
    """The agent's pane larger, then smaller, than volee's window."""
    if rex:
        # A Rex session with no client attached is laid out at 80x24 whatever is split:
        # the panes cannot be made larger or smaller than the view, so tmux covers this.
        return
    for cols, rows, said in ((260, 70, "part of its screen"),
                             (100, 30, "its pane is smaller: volee does not resize a tmux pane")):
        K.tmux_window_size(j, agent.pane, cols, rows)
        j.require("the agent's pane is {}x{}".format(cols, rows),
                  j.wait(lambda: j.tmux("display-message", "-p", "-t", agent.pane.window,
                                        "#{pane_width}x#{pane_height}").stdout.strip()
                         == "{}x{}".format(cols, rows), 10))
        ui.keys("Enter")
        word = "size{}".format(cols)
        j.check("the view says what a pane of {}x{} changes".format(cols, rows),
                ui.sees(said, timeout=15), ui.screen())
        j.require("i writes to it", N.write(ui, agent.name))
        text = "Reply OK only, no tools. Tag " + word
        ui.type(text)
        ui.keys("Enter")
        j.check("keys still reach an agent in a pane {}x{}".format(cols, rows),
                K.submitted(j, agent, text))
        j.require("the agent answers", K.rest(j, agent))
        N.leave(ui, agent.name)
    K.tmux_window_size(j, agent.pane, 200, 50)


# Letters that are commands of volee, here or in a window that ended.
REST = "quit then delete or remove it"


def leaves(j, rex, ui, shell, written=True):
    """An agent started as the pane's own command (the pane closes when it leaves: GONE)
    or from a shell (the shell stays: LEFT) quits while it is viewed: in INSERT when it is
    `written` to, where what is typed stays a text, or in NORMAL."""
    label = ("left" if shell else "gone") + ("" if written else "read")
    agent = K.start_agent(j, label, rex=rex, shell=shell)
    j.require("the {} agent rests".format(label), K.rest(j, agent))
    K.clear_filter(ui)  # the filter an earlier view left
    j.require("volee lists it", ui.sees(agent.name, timeout=40))
    j.require("its view opens ({})".format(label),
              (K.talk_to if written else K.open_view)(j, ui, agent))
    # The agent ends by what is typed in its own pane, not through volee.
    if written:
        ui.type("Look at the total first, ")
        j.require("the start of a sentence is the agent's",
                  j.wait(lambda: "Look at the total first," in agent.pane.screen(), 10))
        agent.pane.keys("ctrl+c", "ctrl+c", "ctrl+c", pause=0.3)
    else:
        agent.pane.type("/exit")
        agent.pane.keys("Enter")
    word = "LEFT" if shell else "GONE"
    j.check("the view says " + word + " when the agent " + (
        "leaves a shell behind" if shell else "closes its pane"),
            ui.sees(word, "nothing you type is sent", timeout=40, every=0.05))
    if not written:
        time.sleep(1)
        ui.keys("Enter")
        j.check("read in NORMAL, Enter goes back to volee", ui.lacks(word))
        return
    j.check("nothing is waiting to be sent yet, and volee says where a text goes",
            ui.sees("What you type now is not sent: it stays here."), ui.screen())
    marker = j.prefix + "-leak"
    line = "touch " + os.path.join(j.sandbox.trials, marker)
    time.sleep(4)  # A pause makes no command of what follows.
    ui.type(line)
    ui.keys("Enter")
    time.sleep(2)
    for letter in REST:
        ui.type(letter, pause=0.05)
    time.sleep(1)
    j.check("the letters and Enter are a text in sight, that is not sent",
            ui.sees("Not sent, select it to copy it:", line[-20:], REST, word), ui.screen())
    j.check("and none of it acted: the same conversation, and volee behind it",
            ui.sees(agent.name, " VOLEE ") and "volee-ended" not in ui.screen(), ui.screen())
    ui.show("what was not sent, " + word)
    x, y = M.find(ui, REST)
    J.write_text(j.copied, "(nothing)")
    M.drag(ui, (x, y), (x + len(REST) - 1, y))
    j.check("a drag copies it", j.wait(
        lambda: J.read_text(j.copied).strip() == REST, 5, 0.1),
        repr(J.read_text(j.copied)))
    if shell:
        j.check("the shell's line stays empty", marker not in agent.pane.screen())
        j.check("and nothing ran in that shell",
                not os.path.exists(os.path.join(j.sandbox.trials, marker)))
        ui.keys("Escape", pause=0)
    else:
        j.check("the pane is gone", not agent.pane.runs())
        ui.keys("ctrl+q", pause=0)
    j.check("{} pressed once goes back to volee".format("esc" if shell else "ctrl+q"),
            ui.lacks(word, timeout=2, every=0.1) and "volee-ended" not in ui.screen(), ui.screen())


def main():
    J.main("live-view", run, sandbox="gamma", description=__doc__)


if __name__ == "__main__":
    main()
