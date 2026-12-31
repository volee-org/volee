"""One coordinator, whatever the person does with its conversation, and across the update.

A lead, a coordinator of a mission and a worker under it, all opened by hand in a terminal
(haiku). With `VOLEE_JOURNEY_OLDER`, they start and are linked under that older volee, the
person clears the worker there, and volee is then updated while the three run: the program is
replaced, the daemon restarted. That is what a person has on the day of the update.

The worker cleared before the update is the worker again; the lead moves to the background with
the left arrow, before volee heard anything new of it, beside a copy of its conversation that the
person made by hand and works in: that one never takes the place. Then the person clears the conversation
of the coordinator twice, once more in the middle of a turn, once more while the daemon is
stopped; goes back to an earlier conversation with `/resume`; and moves it to the background
too, then closes its terminal at once. Each time the new session has the place, the mission, the agent above, the agents under and
the colours, once Claude Code lists it. A report of the worker reaches that one, which is told
its role at its first turn; that of a turn that ended a moment before a clear too, once. The
session before is not listed by volee, nor running, nor started again by a report, a message or
`volee resume`. Then the person ends the last one: the report is said to the lead, and nobody is
started. Last, a session that was launched for a mission of its own and
linked since as a worker of another one delivers there and is released from it.

Proved by the hooks volee stored, `claude agents --json`, the transcripts, `volee ls --json` and
git; never by what an agent says.

    VOLEE_JOURNEY_OLDER=<a copy of volee 0.25> python3 journeys/clear_keeps_role.py

Without `VOLEE_JOURNEY_OLDER` the same is done on this build alone, and the run says that the
update is not checked.
"""
import json
import os
import re
import subprocess
import time

import common as C
import journey as J
from child_report import REPORT, report_of, turns_with
from common import REST, listed, state
from stale_window import install, version_of

# The longest wait of a report before it leaves: at most one wake a minute for each agent.
WAKE = 75


def running(j, session):
    return [s for s in j.claude_sessions() if s.get("sessionId") == session and s.get("pid")]


def rows(j):
    """Every agent `volee ls --json` lists: `listed` has one for each name, and two sessions of
    the same agent have the same name."""
    try:
        return json.loads(j.volee("ls", "--json").stdout or "[]")
    except json.JSONDecodeError:
        return []


# What the person answers to an agent that asks them what to do with a report of volee.
ANSWER = "Nothing for now: end your turn."
OWN_WORDS = "Type something else"


def asked(screen):
    """The question Claude Code shows on `screen`: its first line, and the lines of its choices,
    or None. The line that says what the keys do there is among the last ones."""
    lines = [line.strip() for line in screen.splitlines()]
    if not any("enter to select" in line and "esc to cancel" in line for line in lines[-6:]):
        return None
    title = max([at for at, line in enumerate(lines) if line.startswith("Ask ·")], default=0)
    first = next((line.lstrip("│ ").strip() for line in lines[title:] if line.startswith("│ ")), "")
    return first, [line for line in lines[title:] if re.match(r"(❯ +)?\d+\. ", line)]


def answers_its_question(j, agent, row):
    """An agent may ask the person what to do with a report instead of ending its turn: volee
    tells it to ask with the question tool, and shows it waiting. The person answers in the
    terminal of the agent, in their own words, which the last choice of every question of Claude
    Code takes: the agent ends its turn, as after any answer. Said in the output with the first
    line of the question; nothing is pressed where no question is on the screen, and a question
    is answered twice at most for one agent."""
    pane = agent.pane
    waits = row.get("state") if isinstance(row.get("state"), dict) else {}
    question = asked(pane.screen()) if (waits.get("request") or {}).get("kind") == "question" else None
    j.answered = getattr(j, "answered", {})
    if not question or j.answered.get(agent.name, 0) >= 2 or not any(
            OWN_WORDS in choice for choice in question[1]):
        return False
    j.answered[agent.name] = j.answered.get(agent.name, 0) + 1
    j.say("{} asks the person: {}".format(agent.name, question[0][:160]))
    on_it = lambda: any(choice.startswith("❯") and OWN_WORDS in choice
                        for choice in (asked(pane.screen()) or ("", []))[1])
    for _ in question[1]:
        if on_it():
            break
        pane.keys("Down")
    typed = lambda: ANSWER in pane.screen()
    pane.type(ANSWER, pause=1)
    if not j.wait(typed, 3, 1):
        pane.keys("Enter")  # The choice opens the field before it takes the words.
        pane.type(ANSWER, pause=1)
    j.say("the person answers it in their own words{}: {}".format(
        "" if typed() else ", which the screen does not show", ANSWER))
    pane.keys("Enter")
    j.wait(lambda: asked(pane.screen()) is None, 10, 1)
    return True


def fresh(j, source):
    """The session that started with `source`, by the hooks volee stored, that Claude Code lists
    and that the journey does not know yet, or None. The spare one it prepares is never listed."""
    found = []
    for event in j.events():
        payload = event.get("payload")
        if isinstance(payload, str):
            payload = json.loads(payload)
        session = event.get("session_id") or (payload or {}).get("session_id")
        if event.get("event") == "SessionStart" and (payload or {}).get("source") == source \
                and session not in j.ids:
            found.append(session)
    if not found:
        return None
    there = [s.get("sessionId") for s in j.claude_sessions(unfiltered=True) if s.get("pid")]
    return next((session for session in found if session in there), None)


def spares(j):
    """The programs that Claude Code's background service of the run has ready, by `ps`: their
    command names no session, before and after one takes a conversation."""
    taken = [s.get("pid") for s in j.claude_sessions(unfiltered=True)]
    return [pid for pid, command in j.helpers_left().items()
            if "--bg-spare" in command and "bg-pty-host" not in command and pid not in taken]


def measured(j, before, session):
    """How far from the end of the last turn of `before` its copy `session` says that the last
    answer was, in milliseconds, and what it said."""
    events = [e for e in j.events() if e.get("session_id") in (before, session)]
    start = next(e for e in events if e["session_id"] == session)
    payload = start.get("payload")
    payload = json.loads(payload) if isinstance(payload, str) else payload or {}
    ago = payload.get("seconds_since_last_response")
    ends = [e["received_at"] for e in events if e["session_id"] == before and e["event"] == "Stop"]
    if not isinstance(ago, int) or not ends:
        return None, ago
    return abs(start["received_at"] - ago * 1000 - ends[-1]), ago


def take(j, session):
    j.ids.append(session)
    j._write_allowed()
    return session


def told(j, session, role):
    """Whether `session` was told its role: a hook's words, in its transcript."""
    words = "volee still follows it as " + role
    return any(words in json.dumps(entry) for entry in J.Agent(j, "", session, None).transcript())


def reports(j):
    """The reports volee wrote for the agents above."""
    try:
        with open(os.path.join(j.workdir, "state", "child-reports.json"), encoding="utf-8") as file:
            return json.load(file).get("reports", [])
    except (OSError, json.JSONDecodeError):
        return []


def start(j):
    """Starts the daemon: that of the older volee when there is one. Returns what updates it."""
    given = os.environ.get("VOLEE_JOURNEY_OLDER")
    if not given:
        j.say("NOT CHECKED: agents that ran before the update (VOLEE_JOURNEY_OLDER is not set)")
        j.require("the journey's daemon starts", j.start_daemon())
        return lambda: None
    newer, older = j.binary, os.path.abspath(given)
    old, new = version_of(older), version_of(newer)
    j.require("the two builds have versions that differ", old and new and old != new,
              "{} / {}".format(old, new))
    # One path, whose file is replaced, as an installer does: the hooks of the sessions that
    # run call the new program after that.
    installed = os.path.join(j.workdir, "install", "volee")
    install(older, installed)
    j.binary = j.guard.own = installed
    j._write_wrapper()
    j.require("the daemon of volee " + old + " starts", j.start_daemon())

    def update():
        j.require("the older daemon stops", j.stop_daemon())
        j.daemon_pid = j.daemon = None
        install(newer, installed)
        j.require("volee " + new + " starts on what the older one left", j.start_daemon(),
                  j.volee("daemon", "status").stdout)
    return update


def run(j):
    j.config("agents = { poll_interval = 2 },\n  reports = { wake = true },\n")
    update = start(j)
    mission = j.prefix + "-clear"

    # ---- the agents ------------------------------------------------------------------------------
    # A report may make any of them look at volee: nobody is there to allow it.
    lead = j.agent("lead", "Reply with the single word ready.", mode="auto")
    boss = j.agent("boss", "Reply with the single word ready.", mode="auto")
    worker = j.agent("worker", "Reply with the single word ready.", mode="auto")
    # It has no role: once it is in the background, Claude Code has a program ready for the next.
    first = j.agent("first", "Reply with the single word ready.", mode="auto")
    for agent in (lead, boss, worker, first):
        j.require(agent.name + " rests", j.wait(agent.resting, 90, 1))

    def linked(*words):
        return j.wait(lambda: j.volee("link", *words).returncode == 0, 30, 2)
    j.require("the lead is linked", linked(lead.session_id, "lead"))
    j.require("the coordinator is", linked(boss.session_id, "mission", mission, "--lead", lead.name))
    j.require("and its worker", linked(worker.session_id, "worker", "--mission", mission))
    row = lambda agent: listed(j).get(agent.name) or {}
    for agent in (boss, worker):
        j.require("volee has " + agent.name + " in the mission", j.wait(
            lambda: row(agent).get("mission") == mission, 30, 1), row(agent))
    places = {agent.name: row(agent).get("place") for agent in (lead, boss, worker)}

    def rests(agent):
        """It rests, and goes on resting: a report on its way wakes it a few seconds later. One
        that asks the person what to do with such a report is answered as the person would."""
        def calm():
            answers_its_question(j, agent, row(agent))
            return state(row(agent)) in REST

        def quiet():
            return j.wait(calm, 180, 2) and not j.wait(
                lambda: state(row(agent)) not in REST, 12, 1)
        j.require(agent.name + " rests", j.wait(quiet, 240, 1), row(agent))

    def clear(agent):
        agent.pane.type("/clear", pause=1)
        agent.pane.keys("Enter")

    def cleared(agent, timeout=30):
        """The session a `/clear` gave."""
        found = j.wait(lambda: fresh(j, "clear"), timeout, 1)
        j.require("Claude Code cleared the conversation of " + agent.name, found,
                  agent.pane.screen()[-600:])
        return take(j, found)

    into_ready = []

    def moved(agent, before=None):
        """The session the left arrow gave. With `before`, the session it leaves, Claude
        Code has a program ready, and may take it or start another one."""
        rests(agent)
        ready = j.wait(lambda: spares(j), 60, 1) if before else []
        agent.pane.keys("Left")
        found = j.wait(lambda: fresh(j, "fork"), 30, 1)
        j.require("the conversation of " + agent.name + " is in the background", found,
                  agent.pane.screen()[-600:])
        if before:
            # Claude Code starts another one when it does not want the one it has.
            pid = running(j, found)[0]["pid"]
            command = subprocess.run(["ps", "-ww", "-o", "command=", "-p", str(pid)],
                                     capture_output=True, text=True, check=False).stdout.strip()
            j.say("{} is in {}, {}: {}".format(agent.name, pid, "a program that was ready"
                  if pid in (ready or []) else "not one that was ready " + str(ready), command[:240]))
            into_ready.append(pid in (ready or []))
            far, ago = measured(j, before, found)
            j.check("its first hook says when the last answer was: {} s ago, {} ms from the end "
                    "of the turn".format(ago, far), far is not None and far <= 3000)
        return take(j, found)

    # ---- before the update, and the update -------------------------------------------------------
    clear(worker)
    hand = cleared(worker)
    time.sleep(6)  # Two listings: the older volee saw the worker with its new session.
    rests(boss)
    update()
    ui = j.interface()
    j.require("the interface is up", C.up(ui))
    now = {lead.name: lead.session_id, boss.name: boss.session_id}
    colours = {}
    for agent in (lead, boss):
        colours[agent.name] = j.wait(lambda: row(agent).get("plumage"), 60, 1)
        j.check(agent.name + " has colours", colours[agent.name], row(agent))

    def under(name, session, how):
        """The agent `name` is under `session`."""
        parent = lambda: (listed(j).get(name) or {}).get("parent")
        j.check(how + ": " + name + " is under it", j.wait(
            lambda: parent() == session, 30, 1), listed(j).get(name))

    def follows(agent, session, before, how):
        """`session` is the agent now, and `before` is nothing any more."""
        j.check(how + ": the new session has its place", j.wait(
            lambda: row(agent).get("session_id") == session
            and row(agent).get("place") == places[agent.name], 60, 1), row(agent))
        j.check(how + ": the one before is in no list of volee", j.wait(
            lambda: before not in [a.get("session_id") for a in rows(j)], 15, 1),
            [(a.get("name"), a.get("session_id")) for a in rows(j)])
        if agent.name in colours:
            j.check(how + ": with the same colours", j.wait(
                lambda: row(agent).get("plumage") == colours[agent.name], 15, 1), row(agent))
            now[agent.name] = session

    def boss_follows(session, before, how):
        follows(boss, session, before, how)
        j.check(how + ": in the same mission", row(boss).get("mission") == mission, row(boss))
        under(boss.name, now[lead.name], how)
        under(worker.name, session, how)

    def hears(session, before, how):
        """A turn of the worker is reported to `session` alone."""
        new, old = (J.Agent(j, boss.name, one, None) for one in (session, before))
        had, was = len(turns_with(new, REPORT)), len(turns_with(old, REPORT))
        sent = j.volee("tell", worker.name, "Reply with the single word pear.", "--wait", "60")
        j.require(how + ": the worker does a turn", sent.returncode == 0, sent.stderr[-300:])
        j.check(how + ": its report reaches the new session", j.wait(
            lambda: len(turns_with(new, REPORT)) > had, 180, 2), len(turns_with(new, REPORT)))
        j.check(how + ": not the one before, which nobody started",
                len(turns_with(old, REPORT)) == was and not running(j, before), running(j, before))
        rests(boss)

    # ---- the worker, cleared before the update ---------------------------------------------------
    follows(worker, hand, worker.session_id, "the worker, cleared before the update")
    j.check("it is in the mission again", row(worker).get("mission") == mission, row(worker))
    under(worker.name, boss.session_id, "the worker, cleared before the update")

    # ---- the lead, to the background: nothing was heard of it since the update -------------------
    # The person made a copy of its conversation by hand, and works in both.
    by_hand = j.prefix + "-by-hand"
    copy = j.window(["claude", "--model", j.model, "--name", by_hand, "--resume", lead.session_id,
                     "--fork-session", "--permission-mode", "auto", "--setting-sources",
                     "project,local", "--settings", j.hook_settings()], name="by-hand")
    other = j.wait(lambda: fresh(j, "fork"), 60, 1)
    j.require("the person copies the conversation of the lead by hand", other, copy.screen()[-600:])
    take(j, other)
    copy.type("Reply with the single word plum.", pause=1)
    copy.keys("Enter")
    done = lambda: [e for e in j.events() if e["session_id"] == other and e["event"] == "Stop"]
    j.require("and works in it", j.wait(done, 90, 1), copy.screen()[-600:])
    placed = lambda: next((a for a in rows(j) if a.get("session_id") == other), {}).get("place")
    j.require("volee lists it, as nobody's", j.wait(placed, 30, 1), rows(j))
    its_own = placed()
    left = moved(first)
    j.check("the copy made by hand has no role while the lead is there", placed() == its_own
            and row(lead).get("session_id") == lead.session_id, (placed(), row(lead)))
    away = moved(lead, lead.session_id)
    follows(lead, away, lead.session_id, "the lead, moved to the background")
    under(boss.name, away, "the lead, moved to the background")
    j.check("the copy made by hand did not take its place", placed() == its_own, placed())
    copy.type("/exit", pause=1)
    copy.keys("Enter")
    j.require("the person leaves the copy", j.wait(lambda: not running(j, other), 30, 1))
    # What a first terminal says when it is closed after the left arrow.
    j.tmux("kill-window", "-t", first.pane.window)
    time.sleep(6)
    said = [e["event"] for e in j.events() if e["session_id"] == first.session_id][-3:]
    j.say("the terminal it left was closed: its last hooks are {}, and the one in the background "
          "{}".format(said, "runs" if running(j, left) else "does not run"))
    ui.show("the lead, in the background")

    # ---- the coordinator, cleared twice in a row -------------------------------------------------
    rests(boss)
    clear(boss)
    one = cleared(boss)
    clear(boss)
    two = cleared(boss)
    boss_follows(two, boss.session_id, "cleared twice")
    hears(two, boss.session_id, "cleared twice")
    j.check("at its first turn it is told that it is the coordinator",
            told(j, two, "the coordinator of the mission"))
    j.check("and so was the worker, at its own", told(j, hand, "a worker of the mission"))
    ui.show("the coordinator, cleared twice")

    # ---- the worker, cleared right after its turn, before volee says that it ended ---------------
    ends = [r["key"] for r in reports(j) if r["key"].startswith("e:" + hand + ":")]
    j.check("the clear alone was reported as the end of no turn",
            ends and not [key for key in ends if ":at" in key], ends)
    rests(worker)
    new = J.Agent(j, boss.name, two, None)
    had = len(turns_with(new, REPORT))
    sent = j.volee("tell", worker.name, "Reply with the single word lime.", "--wait", "60")
    j.require("the worker does a turn, and is cleared at once", sent.returncode == 0,
              sent.stderr[-300:])
    clear(worker)
    again = cleared(worker)
    at = lambda name: max([e["received_at"] for e in j.events() if e["event"] == name
                           and e["session_id"] == hand] or [0])
    gap = at("SessionEnd") - at("Stop")
    if gap < 6000:
        j.check("the turn that ended {} ms before the clear is reported".format(gap), j.wait(
            lambda: len(turns_with(new, REPORT)) > had, 90, 2), reports(j)[-3:])
        time.sleep(8)
        said = [r for r in reports(j) if r["child"] == again and "lime" in json.dumps(r).lower()]
        j.check("once", len(said) == 1, said)
    else:
        j.say("NOT CHECKED: a turn that ended right before a clear ({} ms)".format(gap))
    hand = again

    # ---- in the middle of a turn -----------------------------------------------------------------
    pane = boss.pane
    pane.type("Use the Bash tool to run exactly: sleep 12. Then reply with the single word done.")
    pane.keys("Enter")
    j.require("it works", j.wait(
        lambda: state(row(boss)) == "working", 30, .5), row(boss))
    clear(boss)
    j.check("nothing moves before the end of the turn", not fresh(j, "clear")
            and row(boss).get("session_id") == two, row(boss))
    three = cleared(boss, timeout=90)
    boss_follows(three, two, "cleared during a turn")

    # ---- with the daemon stopped -----------------------------------------------------------------
    rests(boss)
    j.require("the daemon stops", j.stop_daemon())
    clear(boss)
    alone = j.wait(lambda: next((s["sessionId"] for s in j.claude_sessions(unfiltered=True)
                                 if s.get("name") == boss.name and s.get("sessionId") != three
                                 and s.get("pid")), None), 30, 1)
    j.require("Claude Code cleared the conversation with no daemon", alone)
    take(j, alone)
    j.require("the daemon starts again", j.start_daemon())
    boss_follows(alone, three, "cleared without the daemon")
    hears(alone, three, "cleared without the daemon")
    j.check("it is told its role too", told(j, alone, "the coordinator of the mission"))

    # ---- back to an earlier conversation ---------------------------------------------------------
    pane.type("/resume " + two, pause=1)
    pane.keys("Enter")
    j.require("the person goes back to an earlier conversation", j.wait(
        lambda: running(j, two), 30, 1), pane.screen()[-600:])
    boss_follows(two, alone, "taken back")
    refused = j.volee("resume", alone)
    j.check("volee resume does not start the one it left", refused.returncode != 0
            and not running(j, alone), (refused.stdout, refused.stderr))

    # ---- the left arrow --------------------------------------------------------------------------
    last = moved(boss, two)
    if not any(into_ready):
        j.say("NOT CHECKED: an agent that a program of Claude Code that was ready takes")
    # Its program says the end of the session it left, which goes on.
    j.tmux("kill-window", "-t", pane.window)
    boss_follows(last, two, "moved to the background")
    hears(last, two, "moved to the background")
    ui.show("the coordinator, in the background")
    for agent in (lead, boss, worker):
        same = [a for a in rows(j) if a.get("name") == agent.name]
        j.check("volee lists one " + agent.name + ", in all", len(same) == 1, same)
    sent = j.volee("tell", boss.name, "Reply with the single word plum.", "--wait", "60")
    j.check("a message by its name reaches the session in the background", sent.returncode == 0
            and any("plum" in p for p in J.Agent(j, boss.name, last, None).prompts()),
            sent.stderr[-300:])
    before = (boss.session_id, one, two, three, alone)
    j.check("none of the five sessions before it runs", not [s for s in before if running(j, s)])

    # ---- the person ends it ----------------------------------------------------------------------
    rests(boss)
    short = running(j, last)[0].get("id") or "?"
    j.require("it is selected", C.find(ui, boss.name), ui.screen())
    ui.keys("Space", "a", "k")
    j.require("the window names the session in the background",
              ui.sees("claude stop " + short, timeout=20), ui.screen()[-900:])
    time.sleep(1.2)
    ui.keys("y")
    j.require("the person ends it", j.wait(lambda: not running(j, last), 40, 1), running(j, last))
    sent = j.volee("tell", worker.name, "Reply with the single word fig.", "--wait", "60")
    j.require("the worker does one more turn", sent.returncode == 0, sent.stderr[-300:])
    # An agent ended on purpose is not started again: the one above it is told.
    given_up = lambda: "ended on purpose" in (report_of(j, boss.name).get("why") or "")
    j.check("its report says that it was ended on purpose", j.wait(given_up, 60, 1),
            report_of(j, boss.name))
    started = j.wait(lambda: [s for s in (*before, last) if running(j, s)], WAKE, 3)
    j.check("and nobody is started for it, the last one nor those before", not started, started)
    texts = lambda: [t for t in J.Agent(j, lead.name, away, None).prompts() if REPORT in t]
    j.check("the lead hears in its place what the worker did", j.wait(
        lambda: [t for t in texts() if 'could not reach the coordinator "' + boss.name in t
                 and worker.name in t], 90, 2), texts()[-1:])

    # ---- linked elsewhere than where it was launched ---------------------------------------------
    launched_elsewhere(j, mission)
    j.check("q quits", C.quits(ui))


def launched_elsewhere(j, mission):
    """An agent launched for its own mission, linked as a worker of another one with a branch."""
    host, guest = j.prefix + "-host", j.prefix + "-guest"
    ready = ("There is nothing to do. Say so with the `volee done` command of your instructions, "
             "then reply with the single word ready.")

    def launch(name, more=""):
        done = j.volee("launch", "worker", j.sandbox.path, name, ready + more, "--model", "haiku",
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
    row = launch(guest, " Later I ask you in volee for a commit, link you to another mission, and "
                 "ask you to deliver that commit there with `volee deliver`: you have my yes for "
                 "each of these, do it when it comes and ask nothing.")
    folder = row["cwd"]
    j.require("the guest has a worktree of its own", os.path.isfile(os.path.join(folder, ".git")),
              folder)
    link = j.volee("link", row["session_id"], "worker", "--mission", host)
    j.require("the person links it as a worker of the other mission", link.returncode == 0,
              link.stderr[-300:])
    # Its own work: it delivers nothing that it did not do.
    sent = j.volee("tell", guest, "Create the file guest.txt with the text: work of the guest. "
                   "Commit it with the message `feat: work of the guest`. Do not deliver it yet.",
                   "--wait", "120")
    j.require("it is asked for some work", sent.returncode == 0, sent.stderr[-300:])
    made = lambda: subprocess.run(["git", "-C", folder, "log", "-1", "--format=%s"], check=True,
                                  capture_output=True, text=True).stdout.strip()
    j.require("it commits it", j.wait(lambda: made() == "feat: work of the guest", 120, 2), made())
    j.wait(lambda: state(listed(j).get(guest)) in REST, 60, 1)
    early = j.volee("release", guest)
    j.check("it is not released before it delivered", early.returncode != 0
            and "deliver" in early.stderr + early.stdout, (early.stdout, early.stderr))
    sent = j.volee("tell", guest, "Good. I linked you to the mission " + host + ": it is yours "
                   "now. Deliver that commit to its branch, with the `volee deliver` command of "
                   "your instructions. I ask you nothing else.",
                   "--wait", "120")
    j.require("it is asked to deliver", sent.returncode == 0, sent.stderr[-300:])
    subjects = lambda: j.sandbox.git("log", "--format=%s", "mission/" + host).stdout

    def delivered():
        """Whether it is there. A model may ask first, and volee then waits: the person answers."""
        if "feat: work of the guest" in subjects():
            return True
        if j.volee("answer", guest, "Yes, deliver it now to " + host + ".").returncode == 0:
            j.say("the guest asked before it delivered: the person said yes")
        return False
    j.check("its commit is on the branch of the mission it was linked to",
            j.wait(delivered, 90, 2), subjects())
    j.wait(lambda: state(listed(j).get(guest)) in REST, 60, 1)
    time.sleep(2)
    freed = j.volee("release", guest)
    if "wait for the person" in freed.stderr or "nobody answered" in freed.stderr:
        j.say("it is not released while it waits for the person: " + freed.stderr.strip()[-200:])
        words = "No, leave it as it is. Nothing more to do: end your turn and ask nothing."
        if j.volee("answer", guest, words).returncode != 0:
            j.volee("tell", guest, words, "--wait", "120")
        j.wait(lambda: state(listed(j).get(guest)) not in REST, 5, 0.5)
        j.wait(lambda: state(listed(j).get(guest)) in REST, 60, 1)
        time.sleep(2)
        freed = j.volee("release", guest)
    j.check("then it is released", freed.returncode == 0, (freed.stdout, freed.stderr))
    j.check("the worktree of the mission it was launched for stays", os.path.isdir(folder), folder)


if __name__ == "__main__":
    J.main("clear-keeps-role", run, sandbox="alpha", description=__doc__)
