"""One coordinator, whatever the person does with its conversation.

A lead and a coordinator of a mission, both opened by hand in a terminal (haiku), and a worker
linked under the coordinator. The person clears the conversation of the coordinator twice, then
in the middle of a turn, then while the daemon is stopped; goes back to an earlier conversation
with `/resume`; and moves it to the background with the left arrow. Each time the new session is
the coordinator: same mission, same lead, same colour, its worker under it. A report of the
worker reaches that one, and the session before is not listed by volee, nor running, nor started
again by a report, a message or `volee resume`. Then the person ends the last one: the report
waits, and nobody is started. Last, a session that was launched for a mission of its own and
linked since as a worker of another one delivers there and is released from it.

Proved by the hooks volee stored, `claude agents --json`, the transcripts, `volee ls --json` and
git; never by what an agent says.

    python3 journeys/clear_keeps_role.py
"""
import json
import os
import subprocess
import time

import journey as J
from child_report import REPORT, turns_with
from common import REST, listed, state


def running(j, session):
    return [s for s in j.claude_sessions() if s.get("sessionId") == session and s.get("pid")]


def starts(j, source):
    """The sessions that started with `source`, the oldest first, with the hooks volee stored."""
    found = []
    for event in j.events():
        payload = event.get("payload")
        if isinstance(payload, str):
            payload = json.loads(payload)
        if event.get("event") == "SessionStart" and (payload or {}).get("source") == source:
            found.append(event.get("session_id") or payload.get("session_id"))
    return found


def run(j):
    j.config("agents = { poll_interval = 2 },\n  reports = { wake = true },\n")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the interface is up", ui.sees("1 Tree"))
    mission = j.prefix + "-clear"

    # ---- the agents ---------------------------------------------------------------------------
    lead = j.agent("lead", "Reply with the single word ready.")
    boss = j.agent("boss", "Reply with the single word ready.", mode="auto")
    worker = j.agent("worker", "Reply with the single word ready.")
    for agent in (lead, boss, worker):
        j.require(agent.name + " rests", j.wait(agent.resting, 90, 1))

    def linked(*words):
        return j.wait(lambda: j.volee("link", *words).returncode == 0, 30, 2)
    j.require("the lead is linked", linked(lead.session_id, "lead"))
    j.require("the coordinator is", linked(boss.session_id, "mission", mission, "--lead", lead.name))
    j.require("and its worker", linked(worker.session_id, "worker", "--mission", mission))
    first = j.wait(lambda: listed(j).get(boss.name), 30, 1)
    j.require("volee has the coordinator in its mission", first and first.get("mission") == mission,
              first)
    colours = j.wait(lambda: (listed(j).get(boss.name) or {}).get("plumage"), 30, 1)
    j.check("it has colours", colours, first)
    pane = boss.pane

    def follows(now, before, how):
        """The session `now` is the coordinator, and `before` is nothing any more."""
        row = lambda: listed(j).get(boss.name) or {}
        j.check(how + ": the new session is the coordinator of the mission", j.wait(
            lambda: row().get("session_id") == now and row().get("mission") == mission, 60, 1), row())
        j.check(how + ": under the same lead, with the same colours",
                row().get("parent") == lead.session_id and row().get("plumage") == colours, row())
        j.check(how + ": the worker is under it", j.wait(
            lambda: (listed(j).get(worker.name) or {}).get("parent") == now, 30, 1),
            listed(j).get(worker.name))
        j.check(how + ": the one before is in no list of volee",
                before not in {a.get("session_id") for a in listed(j).values()}, sorted(listed(j)))

    def hears(now, before, how):
        """A turn of the worker is reported to `now` alone."""
        new, old = (J.Agent(j, boss.name, session, None) for session in (now, before))
        had, was = len(turns_with(new, REPORT)), len(turns_with(old, REPORT))
        sent = j.volee("tell", worker.name, "Reply with the single word pear.", "--wait", "60")
        j.require(how + ": the worker does a turn", sent.returncode == 0, sent.stderr[-300:])
        j.check(how + ": its report reaches the new session", j.wait(
            lambda: len(turns_with(new, REPORT)) > had, 180, 2), len(turns_with(new, REPORT)))
        j.check(how + ": not the one before, which nobody started",
                len(turns_with(old, REPORT)) == was and not running(j, before), running(j, before))
        j.require(how + ": it rests again", j.wait(
            lambda: state(listed(j).get(boss.name)) in REST, 180, 2), listed(j).get(boss.name))

    def cleared(count, timeout=30):
        """The session of the `count`th `/clear`."""
        found = j.wait(lambda: starts(j, "clear")[count - 1:count], timeout, 1)
        j.require("Claude Code cleared the conversation, time " + str(count), found,
                  pane.screen()[-600:])
        j.ids.append(found[0])
        j._write_allowed()
        return found[0]

    def clear():
        pane.type("/clear", pause=1)
        pane.keys("Enter")

    # ---- cleared, twice in a row ----------------------------------------------------------------
    clear()
    one = cleared(1)
    clear()
    two = cleared(2)
    follows(two, boss.session_id, "cleared twice")
    hears(two, boss.session_id, "cleared twice")
    ui.show("the coordinator, cleared twice")

    # ---- in the middle of a turn ------------------------------------------------------------------
    pane.type("Use the Bash tool to run exactly: sleep 12. Then reply with the single word done.")
    pane.keys("Enter")
    j.require("it works", j.wait(
        lambda: state(listed(j).get(boss.name)) == "working", 30, .5), listed(j).get(boss.name))
    clear()
    j.check("nothing moves before the end of the turn", len(starts(j, "clear")) == 2
            and (listed(j).get(boss.name) or {}).get("session_id") == two)
    three = cleared(3, timeout=90)
    follows(three, two, "cleared during a turn")

    # ---- with the daemon stopped --------------------------------------------------------------------
    j.require("the daemon stops", j.stop_daemon())
    clear()
    fresh = j.wait(lambda: next((s["sessionId"] for s in j.claude_sessions(unfiltered=True)
                                 if s.get("name") == boss.name and s.get("sessionId") != three
                                 and s.get("pid")), None), 30, 1)
    j.require("Claude Code cleared the conversation with no daemon", fresh)
    j.ids.append(fresh)
    j._write_allowed()
    j.require("the daemon starts again", j.start_daemon())
    follows(fresh, three, "cleared without the daemon")
    hears(fresh, three, "cleared without the daemon")

    # ---- back to an earlier conversation --------------------------------------------------------------
    pane.type("/resume " + two, pause=1)
    pane.keys("Enter")
    j.require("the person goes back to an earlier conversation", j.wait(
        lambda: running(j, two), 30, 1), pane.screen()[-600:])
    follows(two, fresh, "taken back")
    refused = j.volee("resume", fresh)
    j.check("volee resume does not start the one it left", refused.returncode != 0
            and not running(j, fresh), (refused.stdout, refused.stderr))

    # ---- the left arrow -------------------------------------------------------------------------------
    j.require("it rests", j.wait(lambda: state(listed(j).get(boss.name)) in REST, 60, 1))
    pane.keys("Left")
    moved = j.wait(lambda: starts(j, "fork")[-1:], 30, 1)
    j.require("the conversation is in the background", moved, pane.screen()[-600:])
    j.ids.append(moved[0])
    j._write_allowed()
    follows(moved[0], two, "moved to the background")
    hears(moved[0], two, "moved to the background")
    ui.show("the coordinator, in the background")
    j.check("one coordinator of the mission, in all", len(
        [a for a in listed(j).values() if a.get("mission") == mission
         and a.get("session_id") != worker.session_id]) == 1, sorted(listed(j)))

    # ---- the person ends it -------------------------------------------------------------------------------
    pane.keys("Escape", "Escape")
    ended = j.volee("tell", boss.name, "Reply with the single word plum.", "--wait", "60")
    j.check("a message by its name reaches the session in the background", ended.returncode == 0
            and any("plum" in p for p in J.Agent(j, boss.name, moved[0], None).prompts()),
            ended.stderr[-300:])
    j.check("none of the four sessions before it runs",
            not [s for s in (one, two, three, fresh) if running(j, s)])

    # ---- linked elsewhere than where it was launched ---------------------------------------------------------
    launched_elsewhere(j, mission)
    ui.keys("Escape", "q")


def launched_elsewhere(j, mission):
    """An agent launched for its own mission, linked as a worker of another one with a branch."""
    host, guest = j.prefix + "-host", j.prefix + "-guest"
    ready = ("There is nothing to do. Say so with the `volee done` command of your instructions, "
             "then reply with the single word ready.")

    def launch(name):
        done = j.volee("launch", "worker", j.sandbox.path, name, ready, "--model", "haiku",
                       "--effort", "low")
        j.require(name + " is launched", done.returncode == 0, done.stderr[-300:])
        row = j.wait(lambda: listed(j).get(name), 90, 1)
        j.require("volee lists " + name, row)
        j.ids.append(row["session_id"])
        j._write_allowed()
        j.require(name + " rests", j.wait(
            lambda: state(listed(j).get(name)) in REST, 120, 1), listed(j).get(name))
        return listed(j)[name]
    launch(host)
    row = launch(guest)
    folder = row["cwd"]
    j.require("the guest has a worktree of its own", os.path.isfile(os.path.join(folder, ".git")),
              folder)
    link = j.volee("link", row["session_id"], "worker", "--mission", host)
    j.require("the person links it as a worker of the other mission", link.returncode == 0,
              link.stderr[-300:])
    with open(os.path.join(folder, "guest.txt"), "w", encoding="utf-8") as work:
        work.write("work of the guest\n")
    for words in (["add", "guest.txt"], ["commit", "-q", "-m", "feat: work of the guest"]):
        subprocess.run(["git", "-C", folder, *words], check=True, capture_output=True)
    early = j.volee("release", guest)
    j.check("it is not released before it delivered", early.returncode != 0
            and "deliver" in early.stderr + early.stdout, (early.stdout, early.stderr))
    sent = j.volee("tell", guest, "Use the Bash tool to run exactly: " + j.command + " deliver",
                   "--wait", "120")
    j.require("it is asked to deliver", sent.returncode == 0, sent.stderr[-300:])
    subjects = lambda: j.sandbox.git("log", "--format=%s", "mission/" + host).stdout
    j.check("its commit is on the branch of the mission it was linked to", j.wait(
        lambda: "feat: work of the guest" in subjects(), 60, 2), subjects())
    j.wait(lambda: state(listed(j).get(guest)) in REST, 60, 1)
    time.sleep(2)
    freed = j.volee("release", guest)
    j.check("then it is released", freed.returncode == 0, (freed.stdout, freed.stderr))
    j.check("the worktree of the mission it was launched for stays", os.path.isdir(folder), folder)


if __name__ == "__main__":
    J.main("clear-keeps-role", run, sandbox="alpha", description=__doc__)
