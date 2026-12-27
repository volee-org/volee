"""The person stays the person in every terminal, and a lead stays a lead (ADR 0059).

volee is open in a terminal of its own, under `script`, and in private servers of tmux, tuios
and herdr. In each the person writes a message, and again after the client they started is gone
and another one is attached. A command they type with `!` in Claude Code is the agent's: it is
refused, with the one to type in a terminal. A lead (haiku) writes to its worker from a
terminal, then resumed in another process, then from Claude Code's background: while volee does
not list its new process it is told to wait, and then it passes.

Proved by the messages the daemon kept and who it says wrote them, never by what an agent says.

    python3 journeys/who_is_the_person.py
"""
import os
import shutil
import signal
import sys

import journey as J
import ours
import muxkit
import nomux as N
from common import listed
from write_to_agent import letters, select

# Run by the lead: writes once volee takes it, and notes each refusal.
TRY = '''
import subprocess, sys, time
volee, to, words, out = sys.argv[1:]
with open(out, "a") as notes:
    for _ in range(20):
        done = subprocess.run([volee, "tell", to, words, "--wait", "0"], capture_output=True, text=True)
        notes.write("%d %s\\n" % (done.returncode, done.stderr.replace("\\n", " ")))
        if done.returncode == 0:
            break
        time.sleep(2)
print("done")
'''


def run(j):
    j.config("agents = { poll_interval = 8 },\n")
    j.require("the journey's daemon starts", j.start_daemon())
    rest = j.agent("rest", "Reply with the single word ready.")
    lead = j.agent("lead", "Reply with the single word ready.")
    j.require("they rest", j.wait(lambda: rest.resting() and lead.resting(), 90, 1))
    j.require("volee lists them", j.wait(
        lambda: rest.name in listed(j) and lead.name in listed(j), 30, 1))

    def wrote(words, timeout=20):
        found = j.wait(lambda: [l for l in letters(j) if words in l["text"]], timeout, 0.5)
        return found[0] if found else None

    def writes(ui, where):
        """The person writes to the agent in the interface that `ui` shows."""
        words = "Reply with one word. Mark " + where.replace(" ", "-")
        j.require(where + ": the agent is selected", select(ui, rest.name), ui.screen()[-1500:])
        ui.keys("w")
        ui.sees("write to " + rest.name)
        ui.type(words)
        ui.keys("Enter")
        kept = wrote(words)
        j.check(where + ": the message is the person's", kept and not kept.get("from"),
                kept or ui.screen()[-1500:])
        ui.keys("Escape")

    # ---- no multiplexer ------------------------------------------------------------------
    ui = N.interface(j)
    ui.sees("1 Tree")
    writes(ui, "a terminal")
    ui = j.window(["env", "-u", "TMUX", "-u", "TMUX_PANE", "script", "-q", "/dev/null", j.command])
    ui.sees("1 Tree")
    writes(ui, "under script")

    # The terminal of a multiplexer that an agent started keeps the name of its session.
    named = ["env", "CLAUDE_CODE_SESSION_ID=" + lead.session_id]
    ui = j.window(named + [j.command])
    ui.sees("1 Tree")
    writes(ui, "a terminal an agent opened")
    shell = j.window(named + ["sh"])
    told = "tell {} from-a-named-shell".format(rest.name)
    shell.type(j.command + " " + told, pause=1)
    shell.keys("Enter")
    j.check("a command typed there is refused, with the one to type", shell.sees(
        "env -u CLAUDE_CODE_SESSION_ID", timeout=30), shell.screen()[-1500:])
    shell.type("env -u CLAUDE_CODE_SESSION_ID " + j.command + " " + told, pause=1)
    shell.keys("Enter")
    kept = wrote("from-a-named-shell")
    j.check("which writes as the person", kept and not kept.get("from"), shell.screen()[-1500:])

    # ---- the multiplexers ----------------------------------------------------------------
    for kind in (muxkit.Tmux, muxkit.Tuios, muxkit.Herdr):
        mux = kind(j)
        try:
            mux.start()
            muxkit.start_volee(j, mux)
            j.require(mux.name + " shows volee", mux.screen.sees("1 Tree"))
            writes(mux.screen, mux.name)
            # The client goes, with the shell that started it; the server keeps volee.
            j.tmux("kill-pane", "-t", mux.screen.window)
            mux.screen = mux.client({
                "tmux": ["tmux", "-L", "in" + j.id, "attach", "-t", "work"],
                "tuios": ["tuios", "attach", "work"],
                "herdr": ["herdr", "session", "attach", "vj" + j.id]}[mux.name])
            j.require(mux.name + " shows it again", mux.screen.sees("1 Tree"))
            writes(mux.screen, mux.name + " attached again")
        finally:
            mux.stop()
        shutil.rmtree(mux.root, ignore_errors=True)

    # ---- `!` in Claude Code ---------------------------------------------------------------
    rest.pane.keys("!")
    rest.pane.type("{} tell {} typed-with-a-bang".format(j.command, lead.name))
    rest.pane.keys("Enter")
    j.check("`!` is refused, with the command to type in a terminal", rest.pane.sees(
        "in a terminal of yours", "tell {} typed-with-a-bang".format(lead.name), timeout=30),
        rest.pane.screen()[-1500:])
    j.check("and nothing was written", not wrote("typed-with-a-bang", 1))

    # ---- an agent with no role launches ----------------------------------------------------
    def bang(command):
        rest.pane.keys("!")
        rest.pane.type(j.command + " " + command, pause=1)
        rest.pane.keys("Enter")

    top, hand = j.prefix + "-top", j.prefix + "-hand"
    j.require("it rests", j.wait(rest.resting, 90, 1))
    bang("launch lead " + top)
    j.check("not a lead", rest.pane.sees("launches another lead", "launch lead " + top, timeout=60),
            rest.pane.screen()[-1500:])
    j.require("it rests again", j.wait(rest.resting, 90, 1))
    bang("launch worker {} {} 'Reply ready.' --model haiku --effort low".format(j.sandbox.path, hand))
    j.require("a worker, which volee lists", j.wait(lambda: hand in listed(j), 90, 1),
              rest.pane.screen()[-1500:])
    j.ids.append(listed(j)[hand]["session_id"])
    j.check("under its launcher, and no lead came", listed(j)[hand]["place"] == "worker"
            and top not in listed(j), listed(j)[hand])

    # ---- a lead, in each process it has ----------------------------------------------------
    j.require("the person makes a lead", j.volee("link", lead.name, "lead").returncode == 0)
    done = j.volee("link", rest.name, "worker", "--lead", lead.name)
    j.require("with a worker", done.returncode == 0, done.stderr)
    script, notes = os.path.join(j.workdir, "try.py"), os.path.join(j.workdir, "tried-")
    J.write_text(script, TRY)

    def order(which):
        return ("Use the Bash tool to run exactly this command, once, in the foreground, and nothing "
                "else: {} {} {} {} {} {}{}").format(sys.executable, script, j.command, rest.name,
                                                   "from-the-lead-" + which, notes, which)

    def passes(which):
        kept = wrote("from-the-lead-" + which, 120)
        tried = (J.read_text(notes + which) or "").splitlines()
        j.check("the lead, {}: it writes in its own name".format(which),
                kept and kept.get("from") == lead.name, (kept, tried))
        j.check("the lead, {}: until then it is told to wait ({} times)".format(
            which, len([t for t in tried if not t.startswith("0")])),
            all(t.startswith("0") or "wait, then try again" in t for t in tried), tried)

    def ends():
        j.require("the lead rests", j.wait(lead.resting, 90, 1))
        for row in j.claude_sessions():
            if row.get("sessionId") == lead.session_id and row.get("pid"):
                ours.send(ours.known(row["pid"], j.workdir), signal.SIGTERM)
        j.require("its process ended", j.wait(lambda: not lead.listed(), 30, 1))

    allowed = ["--model", j.model, "--name", lead.name, "--setting-sources", "project,local",
               "--settings", j.hook_settings(), "--allowedTools", "Bash"]
    ends()
    lead.pane = j.window(["claude", "--resume", lead.session_id, *allowed, "--", order("resumed")])
    passes("resumed")
    ends()
    done = j.run([j.claude_program, "--bg", "--resume", lead.session_id, *allowed, "--",
                  order("background")], cwd=j.sandbox.path)
    j.require("it goes on in the background", done.returncode == 0, done.stdout + done.stderr)
    passes("background")


if __name__ == "__main__":
    J.main("who-is-the-person", run, sandbox="beta", description=__doc__)
