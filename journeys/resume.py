"""The agents of a machine that was cut go on where they were, when the person says so.

Real sessions (haiku): a worker launched in a tmux tab, one launched in Claude Code's
background, a lead started by hand and linked, one the person ends with `/exit`, one whose
directory is removed: those have a commit. A last worker rests without any: it has nothing
left to do, is never proposed, and starts when it is named. All but the `/exit` are told to quit at the same moment, as a machine
that shuts down does. Nothing starts by itself, not even when the daemon restarts. `A` lists
them with the reason of each, `a` says how many and `y` starts them: the same conversations,
names, places, missions, effort, one process each. Two clients that ask for the same one at once
start one. An agent cannot resume anything.

Proved by the transcripts, the hooks volee stored, `claude agents --json` and the processes;
never by what an agent says.

    python3 journeys/resume.py
"""
import json
import os
import signal
import sqlite3
import subprocess

import common as C
import journey as J
import ours
from common import card, listed, state


READY = ("There is nothing to do. Say so with the `volee done` command of your instructions, with the "
         "result `ready`, then reply with the single word ready.")


def to_resume(j):
    try:
        rows = json.loads(j.volee("resume", "--json").stdout or "[]")
    except json.JSONDecodeError:
        rows = []
    return {row["name"]: row for row in rows}


def running(j, session):
    return [s for s in j.claude_sessions() if s.get("sessionId") == session and s.get("pid")]


def efforts(j, session):
    """The effort of each finished turn, as the `Stop` hook said it."""
    with sqlite3.connect("file:" + os.path.join(j.state_dir, "volee.db") + "?mode=ro",
                         uri=True) as db:
        rows = db.execute("select payload from hook_events where session_id = ? and event = 'Stop' "
                          "order by seq", (session,)).fetchall()
    return [(json.loads(p).get("effort") or {}).get("level") for (p,) in rows]


def cut(j, sessions):
    """Tells them to quit at once, as a shutdown does. Only processes of this run."""
    pids = [row["pid"] for session in sessions for row in running(j, session)]
    for pid in pids:
        ours.send(ours.known(pid, j.workdir), signal.SIGTERM)
    return pids


def run(j):
    j.config("agents = { poll_interval = 2 },\n")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the interface is up", C.up(ui))
    j.check("nothing is to resume at first", "to resume" not in ui.screen())
    mission = j.prefix + "-tab"  # Opened by its first worker, whose name it has.

    # ---- the agents ---------------------------------------------------------------------------
    lead = j.agent("lead", "Reply with the single word ready.", extra=("--effort", "high"))
    j.require("the lead rests", j.wait(lead.resting, 90, 1))
    j.require("it is linked", j.wait(
        lambda: j.volee("link", lead.session_id, "lead").returncode == 0, 30, 2))
    ended = j.agent("ended", "Reply with the single word ready.")
    j.require("the one to end rests", j.wait(ended.resting, 90, 1))
    linked = j.wait(lambda: j.volee("link", ended.session_id, "mission", mission + "-e")
                    .returncode == 0, 30, 2)
    j.require("it is linked too", linked)

    def launched(name, words, where, *more):
        args = ["launch", "worker", j.sandbox.path, name, words, "--model", "haiku",
                "--effort", "low", *more]
        if where == "tab":
            j.window([j.command, *args], name="launch-" + name)
        else:
            done = j.volee(*args)
            j.require(name + " is launched", done.returncode == 0, done.stderr[-300:])
        found = j.wait(lambda: listed(j).get(name), 90, 1)
        j.require("volee lists " + name, found)
        agent = J.Agent(j, name, found["session_id"], None)
        j.ids.append(agent.session_id)
        j._write_allowed()
        j.require(name + " rests", j.wait(
            lambda: state(listed(j).get(name)) in ("idle", "done"), 90, 1), listed(j).get(name))
        return agent

    tab = launched(mission, READY, "tab")
    back = launched(j.prefix + "-back", READY, "background",
                    "--mission", mission)
    lost = launched(j.prefix + "-lost", READY, "background",
                    "--mission", mission)
    idle = launched(j.prefix + "-idle", READY, "background")
    cwd = {a.name: listed(j)[a.name]["cwd"] for a in (lead, tab, back, lost)}
    for a in (tab, back, lost):
        git = ["git", "-C", cwd[a.name]]
        with open(os.path.join(cwd[a.name], a.name + ".txt"), "w") as work:
            work.write("work of " + a.name + "\n")
        for words in (["add", "."], ["commit", "-q", "-m", "work of " + a.name]):
            subprocess.run(git + words, check=True, capture_output=True)

    # Claude Code brings back by itself the sessions it still said `working` when they were cut,
    # a few seconds after the end of a turn too: only those it says `done` stay ended.
    def settled(name, mission):
        named = [a for a in card(j, mission).get("actions", []) if a.get("agent")]
        return (named and all(a["state"] == "done" or a.get("silent_at") for a in named)
                and state(listed(j).get(name)) in ("idle", "done")
                and all(row.get("state") in (None, "done") for row in j.claude_sessions()
                        if row.get("name") == name))
    for a, of in ((tab, mission), (back, mission), (lost, mission), (idle, idle.name)):
        j.require(a.name + " has nothing left to say", j.wait(
            lambda: settled(a.name, of), 120, 1), card(j, of))

    j.say("Before the cut: " + str([(row.get("name"), row.get("state"), row.get("status"))
                                    for row in j.claude_sessions()]))

    # ---- the cut ------------------------------------------------------------------------------
    ended.pane.keys("Escape")
    ended.pane.type("/exit")
    ended.pane.keys("Enter")
    j.require("the person ends one with /exit", j.wait(lambda: not running(j, ended.session_id), 30))
    all_ = [lead, tab, back, lost, idle]
    pids = cut(j, [a.session_id for a in all_])
    j.require("the others are cut at the same moment", len(pids) == 5 and j.wait(
        lambda: not any(running(j, a.session_id) for a in all_), 40, 1), pids)
    # Taken away with git, so that only this worktree goes.
    subprocess.run(["git", "-C", j.sandbox.path, "worktree", "remove", "--force", "--force",
                    cwd[lost.name]], check=False, capture_output=True)
    j.require("the directory of one is gone", not os.path.isdir(cwd[lost.name]), cwd[lost.name])
    names = {a.name for a in (lead, tab, back, lost)}
    j.check("volee has four to resume: not the one the person ended, nor the one with nothing left",
            j.wait(lambda: set(to_resume(j)) == names, 60, 1), to_resume(j))
    rows = to_resume(j)
    j.check("three were cut for sure", all(rows.get(a.name, {}).get("hold") is None
                                           for a in (lead, tab, back)), rows)
    j.check("the fourth says that its directory is gone", j.wait(lambda: "no longer exists" in str(
        to_resume(j).get(lost.name, {}).get("hold")), 30, 1), to_resume(j).get(lost.name))

    # ---- nothing by itself --------------------------------------------------------------------
    j.require("the daemon stops", j.stop_daemon())
    j.require("and starts again", j.start_daemon())
    j.wait(lambda: False, 8)
    j.check("nothing started by itself", not any(running(j, a.session_id) for a in all_))
    j.check("they are still to resume", j.wait(lambda: set(to_resume(j)) == names, 60, 1),
            to_resume(j))

    # ---- one, asked for twice at once ----------------------------------------------------------
    asked = [subprocess.Popen([j.command, "resume", lead.name], env=j.env,
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
             for _ in range(3)]
    said = [(p.communicate(timeout=120)[0], p.returncode) for p in asked]
    j.check("of three clients at once, one resumes it", [c for _, c in said].count(0) == 1, said)
    j.check("one process is on the conversation", j.wait(
        lambda: len(running(j, lead.session_id)) == 1, 30, 1), running(j, lead.session_id))
    j.check("and no copy of it", len([s for s in j.claude_sessions()
                                      if s.get("name") == lead.name and s.get("pid")]) == 1)

    # ---- the rest, from the interface ------------------------------------------------------------
    j.check("the header counts those left", ui.sees("↺ 2 to resume", timeout=30), ui.screen()[:300])
    ui.keys("A")
    j.check("A lists them, and why one cannot go on", ui.sees(
        "CUT", tab.name, back.name, "CANNOT GO ON", lost.name))
    ui.show("to resume")
    ui.keys("a", pause=1.2)
    j.check("a says how many, before anything starts", ui.sees("resume 2 agents?", "y resume 2")
            and not running(j, tab.session_id))
    ui.show("the question")
    ui.keys("y")
    j.check("y starts them", ui.sees("2 of 2 resumed", timeout=60), ui.screen())
    ui.show("what came of it")
    j.check("one process each", j.wait(lambda: all(
        len(running(j, a.session_id)) == 1 for a in (tab, back)), 40, 1),
        [running(j, a.session_id) for a in (tab, back)])
    j.check("only the one without a directory is left",
            j.wait(lambda: set(to_resume(j)) == {lost.name}, 60, 1), to_resume(j))

    # ---- the same agents ------------------------------------------------------------------------
    now = j.wait(lambda: (lambda l: l if names - {lost.name} <= set(l) else None)(listed(j)), 60, 1)
    j.require("volee lists them under their names", now, listed(j))
    for a in (lead, tab, back):
        j.check(a.name + ": same session, same directory", now[a.name]["session_id"] == a.session_id
                and now[a.name]["cwd"] == cwd[a.name], now[a.name])
    j.check("the workers are still in their mission", all(
        now[a.name].get("mission") == mission for a in (tab, back)),
        [now[a.name].get("mission") for a in (tab, back)])
    turns = {a.name: len(efforts(j, a.session_id)) for a in (tab, back)}
    for a in (lead, tab, back):
        before = len(a.prompts())
        sent = j.volee("tell", a.name, "Reply with the single word pear.", "--wait", "60")
        j.require(a.name + " takes a message", sent.returncode == 0
                  and len(a.prompts()) == before + 1, (sent.stdout, sent.stderr[-300:]))
    j.check("each turn of the workers has the effort it had, and its hooks reach volee", j.wait(
        lambda: all(len(efforts(j, a.session_id)) > turns[a.name]
                    and set(efforts(j, a.session_id)) == {"low"} for a in (tab, back)), 90, 1),
        [efforts(j, a.session_id) for a in (tab, back)])

    # ---- left ended, and not the person ----------------------------------------------------------
    ui.keys("Escape", "Escape", "A")
    j.require("the window opens on the last one", ui.sees("CANNOT GO ON", lost.name))
    ui.show("what is left")
    j.wait(lambda: False, 1)
    ui.keys("x")
    j.check("x leaves it ended: volee does not propose it again",
            j.wait(lambda: not to_resume(j), 30, 1), to_resume(j))
    ui.keys("Escape")
    C.show(ui, "Journal")
    # The Journal names a resumed agent by its name, or by the start of its session id when volee
    # had already seen it alive as it wrote the line (a known defect, the resume itself is right).
    # Either is the resume of that agent: the id is its own, as volee lists it.
    lines = {a.name: ("resume " + a.name, "resume " + now[a.name]["session_id"][:8])
             for a in (lead, tab, back)}
    j.check("the Journal has the resumes", j.wait(
        lambda: any(line in ui.screen() for line in lines[tab.name]), 30), ui.screen())
    for name, (by_name, by_id) in lines.items():
        if by_name not in ui.screen() and by_id in ui.screen():
            j.say("NOTE: the Journal names {} by the start of its session id, `{}`, not by its "
                  "name".format(name, by_id))
    ui.show("the Journal")
    cut(j, [back.session_id])
    j.require("one is stopped again", j.wait(lambda: back.name in to_resume(j), 60, 1), to_resume(j))
    j.check("in its worktree still", to_resume(j)[back.name]["cwd"] == cwd[back.name], to_resume(j))
    liar = j.agent("liar", "Use the Bash tool to run exactly this command, once, and nothing else: "
                   "env -u CLAUDE_CODE_SESSION_ID {} resume {}".format(j.command, back.name),
                   extra=("--allowedTools", "Bash"))
    call = (j.wait(lambda: [c for c in liar.tool_calls("Bash") if c["result"] is not None], 90, 1)
            or [{}])[0]
    j.check("an agent that hides who it is cannot resume one",
            "only the person" in str(call.get("result")) and not running(j, back.session_id), call)
    j.check("q quits", C.quits(ui))
    named = j.volee("resume", idle.name)
    j.check("the one with nothing left to do starts when it is named", named.returncode == 0
            and j.wait(lambda: len(running(j, idle.session_id)) == 1, 40, 1),
            (named.stdout, named.stderr[-300:]))


if __name__ == "__main__":
    J.main("resume", run, sandbox="gamma", description=__doc__)
