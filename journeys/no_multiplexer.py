"""volee in a terminal that is in no multiplexer: everything opens inside volee.

volee runs with no `REX_*`, `TMUX`, `TMUX_PANE`, `HERDR_*` or `ZELLIJ*` variable (the shell
records its environment before it starts volee: the proof, with the screens that no longer
say "No multiplexer here"). From the guided start, Enter on step 4 opens the setup session in
volee, as a background session (`claude --bg`) shown by `claude attach` in the terminal volee
holds; `ctrl+q` gives the list back and the session lives; Enter opens it again. A worker
started with `+` opens in volee too, what is typed after `i` reaches it (proved by its transcript, never
by its answer), `ctrl+q` leaves it running and Enter opens it again.

    python3 journeys/no_multiplexer.py
"""
import os
import time

import common as C
import journey as J
import nomux as N
from common import listed, new_worker

SETUP = "volee setup"
TEXT = "Reply OK only, no tools. Tag "


def run(j):
    sandbox = j.sandbox.path
    j.env["CLAUDE_CONFIG_DIR"] = os.path.join(j.home, ".claude")
    j._write_wrapper()
    N.log_claude(j)
    real = J.digest(J.ACCOUNT_SETTINGS)
    j.require("the journey's daemon starts", j.start_daemon())
    os.remove(j.config_file)  # An empty home: the guided start opens by itself.

    # ---- the guided start, to step 4 ------------------------------------------------------
    ui = N.interface(j, cwd=sandbox)
    j.require("the setup opens by itself", ui.sees("welcome to volee", timeout=30))
    N.check_no_multiplexer(j)
    time.sleep(2)  # keys are ignored while the machine is looked at
    ui.keys("Enter")
    C.past_language(ui)
    j.require("colors", ui.sees("the colors of volee"))
    ui.keys("Enter")
    j.require("good practice, asked once, the cursor on `volee proposes`", C.keeps_practice(ui))
    j.require("choices", ui.sees("your choices"))
    ui.keys("Enter")
    ui.sees("Write ", " changes?")
    ui.keys("y")
    j.require("the AI step", ui.card("choose your AI", "Claude Code", timeout=30))
    j.config()
    before = N.session_ids(j)  # Sessions of the same name that an earlier run left behind.
    j.check("step 4 says the session opens in volee, in a terminal of its own, not in a tab",
            ui.sees(N.STEP4_HERE) and N.STEP4_TMUX not in ui.screen() and N.OLD_REFUSAL not in ui.screen())
    ui.keys("Enter")

    # ---- the setup session opens in volee --------------------------------------------------------
    j.require("the setup session opens in volee: Claude Code's screen is in its frame",
              N.opened(ui, SETUP, 90))
    ui.show("the setup session in volee")
    j.check("it opens in NORMAL, and the title names the session",
            ui.sees("i write", "reading " + SETUP, "esc back to the setup"), ui.screen()[-300:])
    j.check("volee does not say there is no multiplexer, nor that it opened a tab",
            N.OLD_REFUSAL not in ui.screen() and N.OLD_TAB_WORDS not in ui.screen())
    call = j.wait(lambda: N.named_call(j, SETUP), 30)
    j.require("volee ran claude for the setup", call)
    j.check("it ran it in the background, with the setup's arguments (--bg, a name, a model)",
            "--bg" in call and "--model" in call, N.show_arguments(call))
    N.check_run_daemon(j)
    session = j.wait(lambda: N.setup_session(j, before), 60, 1)
    j.require("Claude Code lists the setup session", session)
    N.adopt_id(j, session)
    j.check("it is a background session, with a live process",
            session.get("kind") == "background" and J.alive(session.get("pid") or 0), session)
    j.check("volee holds the terminal that shows it: a `claude attach` under volee's process",
            j.wait(lambda: N.held_by_volee(j, session), 30), N.attach_report(j, session))
    j.check("no tab was opened: the journey's tmux has the one window of volee and the "
            "windows it made, no `volee setup` tab",
            not any(name == SETUP for name, _ in j.windows()), [n for n, _ in j.windows()])

    # ---- ctrl+q: the list, and the session lives -----------------------------------------------------
    ui.keys(N.BACK)
    j.check("ctrl+q gives volee's own screen back: the view is gone",
            N.closed(ui, SETUP))
    # A quick session may have handed its list over already: the screen is then the list.
    j.check("it is the step \"your AI is working\" (with the id to attach elsewhere), or, "
            "when the session already ended, its list",
            ui.sees(*N.SETUP_BACK, timeout=20) or ui.sees("your projects", timeout=2))
    ui.show("after ctrl+q")
    j.check("the session lives: Claude Code lists it with a live process",
            N.session_alive(j, SETUP))
    j.check("and the `claude attach` that showed it is gone",
            j.wait(lambda: not N.attach_processes(session), 20))
    # volee lists a session it did not start some seconds after it began: wait for the row.
    j.check("volee lists it (within a minute)", j.wait(lambda: SETUP in listed(j), 90, 2),
            list(listed(j)))

    # ---- Enter opens it again, ctrl+q leaves it ----------------------------------------------------------
    # On the step screen Enter means "show the result now": Esc closes it (the session goes
    # on), and the session is then a row of the list like any background session.
    ui.keys("Escape")
    ui.keys("/")
    ui.type(SETUP)
    ui.keys("Enter")
    ui.keys("Enter")
    j.check("Esc, then Enter on its row, opens it again", N.opened(ui, SETUP, 30))
    j.check("under volee again", j.wait(lambda: N.held_by_volee(j, session), 30))
    ui.keys(N.BACK)
    j.check("ctrl+q again", N.closed(ui, SETUP) and N.session_alive(j, SETUP))
    j.check("the person's own ~/.claude/settings.json did not change",
            J.account_left_alone(real))

    # ---- a worker, from + ------------------------------------------------------------------------------------
    # The wizard is left as a person leaves it: a fresh volee, on its list this time.
    old = ui
    ui = N.interface(j, cwd=sandbox)  # Before the old one goes: a server needs a window.
    j.tmux("kill-window", "-t", old.window)
    j.require("volee opens on its list", C.up(ui, timeout=30))
    worker = j.prefix + "-w"
    new_worker(j, ui, sandbox, worker, "Reply with the single word ok. Use no tool.")
    j.check("the dialog says it opens here, in volee", ui.sees(N.WILL_RUN_HERE))
    ui.keys("Enter")
    found = j.wait(lambda: N.find_session(j, worker, sandbox), 90, 1)
    j.require("Claude Code lists the worker", found)
    N.adopt_id(j, found)
    agent = J.Agent(j, worker, found["sessionId"], None)
    j.check("the worker opens in volee: Claude Code's screen is in its frame",
            N.opened(ui, worker, 60))
    j.check("under volee's process", j.wait(lambda: N.held_by_volee(j, found), 30))
    j.require("the worker has answered its first task", N.resting(j, worker))
    j.require("i writes to it", N.write(ui, worker))
    first = TEXT + "alpha" + j.id
    ui.type(first)
    ui.keys("Enter")
    j.check("what was typed in volee reached the agent: a turn of its transcript",
            j.wait(lambda: first in agent.prompts(), 40), agent.prompts()[-2:])
    j.require("the agent answers", N.resting(j, worker))

    # ---- ctrl+q: it goes on, Enter opens it again ----------------------------------------------------------------
    j.check("ctrl+q, twice, gives the list back", N.leave(ui, worker))
    j.check("the worker continues: its process is alive and Claude Code lists it",
            N.session_alive(j, worker))
    ui.keys("/")
    ui.type(worker)
    ui.keys("Enter")
    ui.keys("Enter")
    j.check("Enter opens it again", N.opened(ui, worker, 30))
    j.require("i writes to it", N.write(ui, worker))
    second = TEXT + "beta" + j.id
    ui.type(second)
    ui.keys("Enter")
    j.check("and it still takes what is typed: a second turn of its transcript",
            j.wait(lambda: second in agent.prompts(), 40), agent.prompts()[-2:])
    j.require("the agent answers", N.resting(j, worker))
    j.check("ctrl+q, twice", N.leave(ui, worker) and N.session_alive(j, worker))
    ui.show("the end")
    j.check("the person's own ~/.claude/settings.json did not change",
            J.account_left_alone(real))
    j.check("no settings file was written in the sandbox",
            J.read_text(j.sandbox.hooks_file) == j.sandbox.hooks_before)


if __name__ == "__main__":
    J.main("no-multiplexer", run, sandbox="beta", description=__doc__)
