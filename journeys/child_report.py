"""The agent above a worker hears when it ends or asks, even when it rests or stopped.

With no multiplexer (every launch is a Claude Code background session), the person starts
a mission (haiku). Its coordinator launches one worker and ends its turn. The worker commits
and ends its turn: volee wakes the resting coordinator with a report (its transcript gets a
"From volee, a report" turn naming the worker, `volee ls --json` says delivered through its
socket), and the coordinator acts on it (a Bash call it was told to make on a report, after
the report in its transcript). Then the coordinator's session is stopped (`claude stop`), the
person launches a second worker under the mission, and when it ends volee resumes the stopped
coordinator with the report. Then a session started by hand, linked as a worker of the
mission, asks a question with the question tool: the report reaches the coordinator with the
question and its choices, and the person answers it with `volee answer` (the worker's
transcript has the answer). Last, nothing loops: a minute later no new report was made.
Proved by transcripts, `volee ls --json` and git, never by what an agent says.

    python3 journeys/child_report.py
"""
import json
import os
import sqlite3

import common as C
import journey as J
from common import listed, state

# How the report on a worker whose turn ended begins, after its name: the one line volee keeps of
# it, and the words the coordinator reads after `The worker "..." of the mission "..." `. A model
# that ends on words volee reads as a wait, or as a question to the one above, ended its turn too.
ENDED = {"ended its turn": "ended its turn",
         "waits for the person, in words": "waits for the person, in words:",
         "says that it waits for the person": "says that it waits for the person:",
         "asks you something": "asks you, in words:"}

REPORT = "From volee, a report"


def turns_with(agent, needle):
    """The positions of the user turns of `agent` whose text has `needle`."""
    found = []
    for index, entry in enumerate(agent.transcript()):
        if entry.get("type") != "user":
            continue
        content = (entry.get("message") or {}).get("content")
        texts = [content] if isinstance(content, str) else [
            block.get("text", "") for block in content or [] if isinstance(block, dict)]
        if any(needle in (text or "") for text in texts):
            found.append(index)
    return found


def bash_after(agent, after, needle):
    """Whether `agent` made a Bash call with `needle` after the entry at `after`."""
    for entry in agent.transcript()[after + 1:]:
        if entry.get("type") != "assistant":
            continue
        for block in (entry.get("message") or {}).get("content") or []:
            if (isinstance(block, dict) and block.get("type") == "tool_use"
                    and block.get("name") == "Bash"
                    and needle in json.dumps(block.get("input") or {})):
                return True
    return False


def doubled(agent):
    """The woken reports that also reached `agent` as a hook's context in the same turn:
    the positions of the turns that carry a report twice."""
    entries = agent.transcript()
    woken = [i for i, e in enumerate(entries) if e.get("type") == "user"
             and "(volee report " in json.dumps((e.get("message") or {}).get("content") or "")]
    again = [i for i, e in enumerate(entries) if e.get("type") == "attachment"
             and (e.get("attachment") or {}).get("type") == "hook_additional_context"
             and REPORT in json.dumps(e)]
    return [w for w in woken if any(abs(w - a) <= 3 for a in again)]


def report_of(j, name):
    """The report field of an agent of `volee ls --json`."""
    return (listed(j).get(name) or {}).get("report") or {}


def run(j):
    sandbox = j.sandbox.path
    git = j.sandbox.git
    mission = j.prefix + "-cr"
    first, second = j.prefix + "-w1", j.prefix + "-w2"
    marks = os.path.join(j.workdir, "marks")
    os.makedirs(marks)
    j.config("agents = { poll_interval = 2 },\n  reports = { wake = true },\n")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))

    objective = (
        "Never release a worker. Launch exactly one worker named {first} in the repository {repo} with this task: create "
        "the file trials/{first}.txt containing ok, run git add trials/{first}.txt and git commit "
        "-m 'feat: add {first}', then end your turn. Then end your turn. Each time volee gives you "
        "a report, run exactly this one Bash command before anything else: touch {marks}/report-$(date +%s) "
        "Never answer a question in the person's place. Never launch another worker."
    ).format(first=first, repo=sandbox, marks=marks)
    launched = j.volee("launch", "mission", mission, objective, "--repo", sandbox,
                       "--model", "haiku", "--effort", "low",
                       "--worker-model", "haiku", "--worker-effort", "low")
    j.require("the person launches the mission with no multiplexer: it starts in the background",
              launched.returncode == 0 and "background" in launched.stdout.lower(),
              (launched.returncode, launched.stdout[:300], launched.stderr[:300]))

    def both():
        found = listed(j)
        return found if mission in found and first in found else None
    found = j.wait(both, 240, 2)
    j.require("volee lists the coordinator and its worker", found, sorted(listed(j)))
    coordinator = J.Agent(j, mission, found[mission]["session_id"], None)
    j.ids.extend([coordinator.session_id, found[first]["session_id"]])
    j._write_allowed()
    j.check("the worker's parent is the coordinator",
            found[first].get("parent") == coordinator.session_id, found[first].get("parent"))

    # ---- 1. a resting coordinator is woken, and acts ------------------------------------
    j.require("the worker commits on its branch", j.wait(
        lambda: git("rev-list", "--count", "main..mission/" + mission).stdout.strip() == "1",
        300, 2), git("log", "--oneline", "-3", "mission/" + mission).stdout)
    reached = j.wait(lambda: turns_with(coordinator, REPORT) and turns_with(coordinator, first),
                     240, 2)
    j.require("the coordinator's transcript has volee's report on the worker", reached,
              [e.get("type") for e in coordinator.transcript()[-6:]])
    at = turns_with(coordinator, REPORT)[0]
    j.check("the report says the worker ended its turn",
            bool(turns_with(coordinator, "ended its turn")))
    delivered = j.wait(lambda: report_of(j, mission).get("state") == "delivered", 60, 2)
    via = str(report_of(j, mission).get("via") or "")
    j.check("volee ls says the report was delivered: on its socket, or with its next hook",
            bool(delivered) and (via == "socket" or via.startswith("hook")),
            report_of(j, mission))
    j.check("the woken coordinator acts on it: the Bash call it was told to make, after the report",
            j.wait(lambda: bash_after(coordinator, at, "report-"), 180, 2))

    # ---- 2. a stopped coordinator is resumed ----------------------------------------------
    j.require("the coordinator rests", j.wait(
        lambda: state(listed(j).get(mission)) in ("idle", "done"), 240, 2),
        state(listed(j).get(mission)))
    short = next((s.get("id") for s in j.claude_sessions()
                  if s.get("sessionId") == coordinator.session_id), None)
    j.require("Claude Code lists the coordinator as a background session", short)
    stopped = j.run([os.path.join(j.workdir, "bin", "claude"), "stop", short])
    j.require("`claude stop` stops it", stopped.returncode == 0, stopped.stderr[:300])
    j.require("volee shows it ended", j.wait(
        lambda: state(listed(j).get(mission)) in ("stopped", "ended", "lost"), 120, 2),
        state(listed(j).get(mission)))
    before = len(turns_with(coordinator, REPORT))
    task = ("Create the file trials/{0}.txt containing ok, run git add trials/{0}.txt and "
            "git commit -m 'feat: add {0}', then end your turn.").format(second)
    again = j.volee("launch", "worker", sandbox, second, task, "--mission", mission,
                    "--model", "haiku", "--effort", "low")
    j.require("the person launches a second worker under the mission", again.returncode == 0,
              (again.stdout[:300], again.stderr[:300]))
    found = j.wait(lambda: listed(j).get(second), 120, 2)
    j.require("volee lists it", found)
    j.ids.append(found["session_id"])
    j._write_allowed()
    j.require("the second worker commits", j.wait(
        lambda: "feat: add " + second in git("log", "--all", "--format=%s").stdout.splitlines(),
        300, 2))
    j.check("the stopped coordinator is resumed with the report on the second worker", j.wait(
        lambda: len(turns_with(coordinator, REPORT)) > before and turns_with(coordinator, second),
        240, 2), len(turns_with(coordinator, REPORT)))
    j.check("Claude Code runs the coordinator again", j.wait(
        lambda: any(s.get("sessionId") == coordinator.session_id and s.get("pid")
                    for s in j.claude_sessions()), 60, 2))

    # ---- 3. a worker's question reaches the coordinator; the person answers it --------------
    j.require("the coordinator rests again", j.wait(
        lambda: state(listed(j).get(mission)) in ("idle", "done"), 240, 2))
    asker = j.agent("asker", "Use the AskUserQuestion tool to ask exactly one question, "
                             "'Which color?', with the two options red and blue. When it is "
                             "answered, reply with the answer in one word and stop.")
    # Claude Code lists it a moment before volee does.
    link = lambda: j.volee("link", asker.session_id, "worker", "--mission", mission)
    j.require("the person links the session as a worker of the mission",
              j.wait(lambda: link().returncode == 0, 30, 2), listed(j).get(asker.name))
    # The model writes the choice as it likes: blue, or Blue.
    j.check("the question reaches the coordinator with its choices", j.wait(
        lambda: turns_with(coordinator, "Which color?") and (
            turns_with(coordinator, "2. blue") or turns_with(coordinator, "2. Blue")),
        240, 2))

    def answered():
        for entry in asker.transcript():
            for block in ((entry.get("message") or {}).get("content") or []):
                if (isinstance(block, dict) and block.get("type") == "tool_result"
                        and "blue" in json.dumps(block.get("content")).lower()):
                    return True
        return False
    done = j.volee("answer", asker.name, "blue")
    j.check("the person answers it with `volee answer`: the worker's question got blue",
            done.returncode == 0 and j.wait(answered, 120, 2),
            (done.stdout[:200], done.stderr[:300]))

    # ---- 4. no loop ---------------------------------------------------------------------------
    # Answered, the asker goes on and ends its turn: that is one more report, and the
    # coordinator's turn on it ends the chain.
    j.check("the asker ends its turn once answered", j.wait(asker.resting, 180, 2))

    def told_and_rested():
        report = report_of(j, mission)
        return (report.get("summary") in [asker.name + " " + how for how in ENDED]
                and report.get("waiting") == 0 and report.get("state") == "delivered"
                and state(listed(j).get(mission)) in ("idle", "done"))
    j.check("the coordinator hears that the asker ended, and rests",
            j.wait(told_and_rested, 300, 2),
            report_of(j, mission))
    j.check("each wake brings its reports once: no hook repeats them in the turn it starts",
            not doubled(coordinator), doubled(coordinator))
    # What would be a loop of volee: a report said again with no new turn of its worker,
    # or a worker that volee writes to again. A coordinator that chooses to write to a
    # worker (one that could not deliver, for instance) gives it a real turn, and the end
    # of that turn is a new fact, reported once: two agents answering each other is theirs.
    workers = (first, second, asker.name)

    def ended(name):
        """How many times the coordinator was told that `name` ended its turn."""
        who = 'The worker "{}" of the mission "{}" '.format(name, mission)
        # In a turn that wakes it or in the answer of a hook, and nowhere else: Claude
        # Code also writes the requests it sends, with their history.
        told = [e for e in coordinator.transcript() if e.get("type") == "user"
                or (e.get("attachment") or {}).get("type") == "hook_additional_context"]
        return sum(json.dumps(e, ensure_ascii=False).count(json.dumps(who + how)[1:-1])
                   for e in told for how in ENDED.values())

    def turns_ended(name):
        """How many turns of `name` ended, as its hooks told the daemon."""
        session = (listed(j).get(name) or {}).get("session_id")
        return len([e for e in j.events(session) if e.get("event") == "Stop"]) if session else 0

    def written_by_volee():
        """The messages volee itself sent to a worker, as the Journal has them."""
        database = os.path.join(j.state_dir, "volee.db")
        store = sqlite3.connect("file:" + database + "?mode=ro", uri=True, timeout=5)
        try:
            return [m for (m,) in store.execute(
                "SELECT message FROM journal WHERE message LIKE 'message to %' "
                "AND message LIKE '% from volee:%' ORDER BY id")]
        finally:
            store.close()

    def count():
        return {name: (ended(name), turns_ended(name)) for name in workers}

    # The window opens once what was told holds for 10 s: a turn that ended just before
    # it, and whose report is handed over inside it, must not read as a report said again.
    seen = [count()]
    def holds():
        seen.append(count())
        return [told for told, _ in seen[-1].values()] == [told for told, _ in seen[-2].values()]
    j.wait(holds, 120, 10)
    before = seen[-1]
    settled, wrote = len(turns_with(coordinator, REPORT)), written_by_volee()
    j.wait(lambda: False, 90)
    counts = count()
    j.check("nothing loops: in the 90 s, no worker has more new reports than new ended turns",
            all(counts[name][0] - before[name][0] <= counts[name][1] - before[name][1]
                for name in workers), (before, counts))
    j.say("reports after 90 s: {} then {}; reports and ended turns of each: {}".format(
        settled, len(turns_with(coordinator, REPORT)), counts))
    j.check("the coordinator was told of each worker that ended",
            all(counts[name][0] >= 1 for name in workers), counts)
    j.check("nothing loops: no report is said again, each is the end of a turn of its worker",
            all(told <= turns for told, turns in counts.values()), counts)
    j.check("nothing loops: volee wrote to no worker again in the next 90 s",
            written_by_volee() == wrote, (wrote, written_by_volee()))
    C.show(ui, "Journal")
    j.check("the Journal has the report lines", ui.sees("report to " + mission, timeout=30))
    ui.show("the Journal")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("child-report", run, sandbox="alpha", description=__doc__)
