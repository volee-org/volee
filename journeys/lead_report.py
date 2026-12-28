"""The lead hears each worker and each coordinator under it: resting or stopped, once.

With no multiplexer (every launch is a Claude Code background session), the person starts a
lead (haiku). Two links are proved, each with the lead at rest and with its session stopped
(`claude stop`):

- a worker straight under the lead. The first one is launched by the lead itself; it commits
  and ends its turn. Others fail (a model that does not exist; a process killed in the middle
  of its turn), or ask with the question tool, and the lead answers with `volee answer`;
- a coordinator under the lead. It launches a worker, hears of it, and rests: the lead hears
  once, after the coordinator read its worker's report. Others fail or ask, the same way.

For each, the lead's transcript has the report exactly once, in a turn of its own (or beside a
tool call), and a stopped lead runs again. At the end nothing loops: 90 s later no agent has a
new report. When the lead asks the person whether to close a mission that is over, they answer
no, leave it. Proved by transcripts and `volee ls --json`, never by what an agent says.

volee wakes an agent once a minute at most, so most of this is waiting for that minute.
VOLEE_JOURNEY_LEADS (1 when it is not set) shares the parts out among that many leads, side by
side under one daemon: each part does and checks the same, with a real lead of its own.

    python3 journeys/lead_report.py
    VOLEE_JOURNEY_LEADS=2 python3 journeys/lead_report.py
"""
import json
import os
import signal
import time

import beside
import journey as J
import ours
from child_report import REPORT, doubled
from common import listed, state

RESTART = "a lead that restarts"
# The parts in the order one lead plays them, and what each takes, in seconds: measured between
# the reports of a gate of 0.28.0, only to share them out.
PARTS = {("worker", False): 220, ("worker", True): 290, ("mission", False): 250,
         ("mission", True): 370, RESTART: 90}


def received(agent, needle):
    """The reports that reached `agent` and say `needle`: a turn volee woke it with, or a
    hook's context. The positions in its transcript."""
    found = []
    for index, entry in enumerate(agent.transcript()):
        if entry.get("type") == "user":
            text = json.dumps((entry.get("message") or {}).get("content") or "", ensure_ascii=False)
        elif (entry.get("type") == "attachment"
              and (entry.get("attachment") or {}).get("type") == "hook_additional_context"):
            text = json.dumps(entry["attachment"], ensure_ascii=False)
        else:
            continue
        # The text is a JSON string inside: its quotes are escaped once or twice.
        if REPORT in text and needle in text.replace("\\", ""):
            found.append(index)
    return found


def stamp(agent, index):
    return agent.transcript()[index].get("timestamp") or ""


def got_blue(agent):
    """Whether the question tool of `agent` came back with blue."""
    return any("blue" in (c["result"] or "").lower() for c in agent.tool_calls("AskUserQuestion"))


def answered(j, lead):
    """The lead may ask the person whether to close a mission it hears is over, as its brief
    says: they answer it, or it waits for them and reads nothing more. Said each time."""
    if state(listed(j).get(lead)) != "needs-input":
        return
    for count in range(1, 5):  # One answer per question of the dialog.
        done = j.volee("answer", lead, *["No, leave everything as it is and wait."] * count)
        if done.returncode == 0:
            j.say("the person answers the lead: " + done.stdout.strip()[:300])
            return


def rests(j, lead, timeout=300):
    """Whether `lead` comes to rest, the person answering what it asks meanwhile."""
    def at_rest():
        answered(j, lead)
        return state(listed(j).get(lead)) in ("idle", "done")
    return j.wait(at_rest, timeout, 2)


def run(j):
    sandbox = j.sandbox.path
    git = j.sandbox.git
    j.config("agents = { poll_interval = 2 },\n  reports = { wake = true },\n"
             "  lead = { answers = true },\n")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", ui.sees("1 Tree"))
    groups = beside.shared_out(PARTS, int(os.environ.get("VOLEE_JOURNEY_LEADS") or 1))

    def commit_task(name):
        return ("Create the file trials/{0}.txt containing ok, run git add trials/{0}.txt and "
                "git commit -m 'feat: add {0}', then end your turn.").format(name)
    ask_task = ("Use the AskUserQuestion tool now to ask exactly one question, 'Which color?', "
                "with the two options red and blue: the person wants that tool for this one, "
                "whatever else you were told. When it is answered, end your turn. Launch nothing.")

    def sleep_task(seconds):
        return ("Run exactly this one Bash command in the foreground, with a timeout of 600000 "
                "ms: sleep {} . Then end your turn. Launch nothing.").format(seconds)

    def under_a_lead(j, lead, parts):
        """Plays `parts` with a lead of their own, and returns it with how many reports it is to
        get."""
        first = j.prefix + "-own"
        itself = ("worker", False) in parts
        task = (("Run exactly this one Bash command, then end your turn: {volee} launch worker {repo} "
                 "{first} \"{task}\" --model haiku --effort low . " if itself else
                 "End your turn now, without doing anything. ") + "Later volee gives you reports. When "
                "a report says an agent asks \"Which color?\", that answer is yours to give, not the "
                "person's: the person decided it is blue. Answer it at once with exactly: {volee} "
                "answer <the agent's name> --question <the id the report gives> blue . For any other report do nothing at all and end "
                "your turn: launch nothing, relaunch nothing, write to nobody, ask nobody."
                ).format(volee=j.binary, repo=sandbox, first=first, task=commit_task(first))
        done = j.run([j.binary, "launch", "lead", lead, task, "--model", "haiku", "--effort", "low"],
                     cwd=sandbox)
        j.require("the person starts a lead with no multiplexer: it runs in the background",
                  done.returncode == 0 and "background" in done.stdout.lower(),
                  (done.stdout[:300], done.stderr[:300]))

        def agent(name, timeout=180):
            """The agent `name` once volee lists it."""
            found = j.wait(lambda: listed(j).get(name), timeout, 2)
            j.require("volee lists " + name, found, sorted(map(str, listed(j))))
            one = J.Agent(j, name, found["session_id"], None)
            j.knows(one.session_id)
            return one

        boss = agent(lead)
        as_lead = dict(j.env, CLAUDE_CODE_SESSION_ID=boss.session_id)

        def session(one):
            return next((s for s in j.claude_sessions() if s.get("sessionId") == one.session_id), {})

        def stop_lead():
            j.require("the lead rests before it is stopped", rests(j, lead), state(listed(j).get(lead)))
            stopped = j.run([os.path.join(j.workdir, "bin", "claude"), "stop", session(boss)["id"]])
            j.require("`claude stop` stops the lead", stopped.returncode == 0, stopped.stderr[:300])
            j.require("volee shows the lead ended", j.wait(
                lambda: state(listed(j).get(lead)) in ("stopped", "ended", "lost"), 120, 2),
                state(listed(j).get(lead)))

        def launch(kind, name, task, model="haiku"):
            """Launched as the lead's own command would: its session is who asks."""
            words = {"worker": ["worker", sandbox, name, task],
                     "mission": ["mission", name, task, "--repo", sandbox,
                                 "--worker-model", "haiku", "--worker-effort", "low"]}[kind]
            done = j.run([j.binary, "launch"] + words + ["--model", model, "--effort", "low"],
                         env=as_lead, cwd=sandbox)
            j.require("{} {} is launched under the lead".format(kind, name), done.returncode == 0,
                      (done.stdout[:300], done.stderr[:300]))
            one = agent(name)
            j.check("its parent is the lead",
                    j.wait(lambda: listed(j).get(name, {}).get("parent") == boss.session_id, 30, 2),
                    listed(j).get(name, {}).get("parent"))
            return one

        places = []  # Where each report is in the lead's transcript.

        def heard(what, needle, stopped):
            """The lead got the report `needle` once, and runs again when it was stopped."""
            def reads_it():
                answered(j, lead)
                return received(boss, needle)
            j.check(what, j.wait(reads_it, 300, 2),
                    (listed(j).get(lead) or {}).get("report"))
            if stopped:
                j.check("the stopped lead runs again", j.wait(lambda: session(boss).get("pid"), 60, 2))
            j.require("and rests again", rests(j, lead), state(listed(j).get(lead)))
            found = received(boss, needle)
            j.check("the report arrived once", len(found) == 1, found)
            places.extend(found[:1])

        if not itself:
            j.require("the lead rests before anything reaches it", rests(j, lead), state(listed(j).get(lead)))
        said = 0
        for kind, stopped in (part for part in parts if part != RESTART):
            role = "worker" if kind == "worker" else "coordinator"
            tag = j.prefix + ("-w" if kind == "worker" else "-c") + ("s" if stopped else "r")
            where = "a stopped lead" if stopped else "a resting lead"
            j.say("---- {}, {}".format(role, where))

            # It finishes.
            if kind == "worker" and not stopped:
                name = first
                child = agent(name)
            else:
                if stopped:
                    stop_lead()
                name = tag + "-end"
                worker = name + "-w"
                goal = commit_task(name) if kind == "worker" else (
                    "Never release a worker. Launch exactly one worker named {} in the repository {} with this task: {} Then "
                    "end your turn. When volee reports that it ended, the objective is reached: end "
                    "your turn, launch nothing more, and write no message to your lead, volee tells "
                    "it.").format(worker, sandbox, commit_task(worker))
                child = launch(kind, name, goal)
            branch = "mission/" + name
            if kind == "mission":
                agent(worker)
            j.require("the work is committed on " + branch, j.wait(
                lambda: git("rev-list", "--count", "main.." + branch).stdout.strip() == "1", 300, 2),
                git("log", "--oneline", "-3", branch).stdout)
            needle = role + ' "' + name + '"' + (
                " ended its turn" if kind == "worker" else ' of the mission "' + name + '" ended its turn')
            heard("{} hears that its {} ended".format(where, role), needle, stopped)
            if kind == "mission":
                own = received(child, 'worker "' + worker + '"')
                j.check("the coordinator heard its worker once, before the lead heard the coordinator",
                        len(own) == 1 and received(boss, needle)
                        and stamp(child, own[0]) < stamp(boss, received(boss, needle)[0]), own)
                j.check("the lead heard nothing of the worker itself",
                        not received(boss, 'The worker "' + worker + '"'))
            said += 1

            # It fails: a model that does not exist at rest, its session stopped mid-turn when the
            # lead is stopped. A coordinator is killed instead: Claude Code starts a killed
            # background session again, it ends its turn, and that is what the lead hears.
            killed = stopped and kind == "mission"
            if stopped:
                stop_lead()
            name = tag + "-bad"
            # Brought back, a killed one may run its command again before it ends its turn: a short one.
            nap = 90 if killed else 500
            child = launch(kind, name, sleep_task(nap) if stopped else commit_task(name),
                           model="haiku" if stopped else "claude-no-such-model")
            if stopped:
                j.require("it is in the middle of its turn", j.wait(
                    lambda: any("sleep {}".format(nap) in json.dumps(c["input"]) for c in child.tool_calls("Bash")),
                    180, 2))
                time.sleep(3)
                if killed:
                    pid = session(child).get("pid")
                    process = pid and ours.known(pid, j.workdir)
                    j.require("its process is known", process, session(child))
                    ours.send(process, signal.SIGKILL)
                else:
                    done = j.run([os.path.join(j.workdir, "bin", "claude"), "stop", session(child)["id"]])
                    j.require("`claude stop` stops it in its turn", done.returncode == 0, done.stderr[:300])
            shape = ("The session of the " if stopped and not killed else "The ") + role + ' "' + name + '"'
            heard("{} hears that its {} {}".format(
                where, role, "was killed and came back" if killed else "failed"), shape, stopped)
            if not killed:
                j.check("as a failure", received(boss, "ended before its turn did" if stopped
                                                 else "stopped on"))
            said += 1

            # It asks, with the question tool.
            if stopped:
                stop_lead()
            name = tag + "-ask"
            child = launch(kind, name, ask_task)
            heard("{} hears the question of its {}, with the choices".format(where, role),
                  role + ' "' + name + '"' + (" asks a question" if kind == "worker" else
                                              ' of the mission "' + name + '" asks a question'), stopped)
            j.check("and answers it: the question tool came back with blue",
                    j.wait(lambda: answered(j, lead) or got_blue(child), 180, 2), child.tool_calls("AskUserQuestion"))
            heard("then hears that it ended its turn",
                  role + ' "' + name + '"' + (" ended its turn" if kind == "worker" else
                                              ' of the mission "' + name + '" ended its turn'), False)
            said += 2

        if RESTART in parts:
            # Claude Code restarts the sessions at rest when it updates itself, at any moment: here,
            # while a report waits for the lead. Its new process reads no hook answer by itself.
            j.say("---- a resting lead that Claude Code restarts")
            j.require("the lead rests", rests(j, lead), state(listed(j).get(lead)))
            name = j.prefix + "-restart"
            launch("worker", name, commit_task(name))
            reports = os.path.join(j.state_dir, "child-reports.json")

            def waits():
                with open(reports) as handle:
                    return any(r["child_name"] == name and r["state"] == "waiting"
                               for r in json.load(handle)["reports"])
            j.require("a report waits for the lead", j.wait(waits, 300, 0.2))
            before = session(boss).get("pid")
            done = j.run([os.path.join(j.workdir, "bin", "claude"), "respawn", session(boss)["id"]])
            j.require("`claude respawn` restarts the lead", done.returncode == 0,
                      (done.stdout[:300], done.stderr[:300]))
            j.check("it has a new process", j.wait(
                lambda: session(boss).get("pid") not in (None, before), 60, 1), session(boss))
            heard("the restarted lead still hears that its worker ended",
                  'worker "' + name + '" ended its turn', False)
            said += 1
        # However the parts are shared out, no lead hears one report only.
        j.check("one lead heard several reports, one after the other", len(places) == said >= 4
                and places == sorted(set(places)), (said, places))
        return boss, said

    names = [j.prefix + "-boss" + (str(n) if n > 1 else "") for n in range(1, len(groups) + 1)]
    # A line says which lead it is about, once there are several.
    several = len(names) > 1
    played = beside.run(j, {
        name if several else "": lambda part, name=name, group=group: under_a_lead(part, name, group)
        for name, group in zip(names, groups)})
    leads = [played[name if several else ""] for name in names]

    for boss, _ in leads:
        j.check("no turn volee woke brings its report twice", not doubled(boss), doubled(boss))
    everyone = [J.Agent(j, n, a["session_id"], None) for n, a in listed(j).items()]

    def counts():
        return {a.name: len(received(a, REPORT)) for a in everyone}
    for boss, said in leads:
        j.check("the lead heard each event, and nothing else",
                j.wait(lambda: rests(j, boss.name) and len(received(boss, REPORT)) <= said, 5),
                (said, len(received(boss, REPORT))))
    settled = counts()
    j.wait(lambda: False, 90)
    j.check("nothing loops: no agent has a new report 90 s later", counts() == settled,
            (settled, counts()))
    ui.keys("4")
    j.check("the Journal has the report lines", j.wait(
        lambda: any("report to " + name in ui.screen() for name in names), 30))
    ui.show("the Journal")
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("lead-report", run, sandbox="beta", description=__doc__)
