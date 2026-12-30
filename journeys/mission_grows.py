"""A mission of one worker grows: a fresh coordinator comes above its agents (ADR 0084).

With no multiplexer, the person starts a lead in the background (haiku) and, as that lead, one
worker: it opens a mission of its name, which nobody coordinates. The worker waits for a file
before it commits. As the lead again, a second worker is launched into that mission, and both
tasks name the same file: volee reads that fact and proposes a coordinator, in the row of the
interface, and says which file. `!` then `y`: the interface starts the coordinator in Claude
Code's background, under a name no agent has, with what volee knows of the mission whole in its
brief. The first worker was never stopped: same session, same process. Both workers are under
the coordinator, which is under the lead; each is told once, at its next step, whom it reports
to. The first worker is let go on, commits, and its report reaches the coordinator and not the
lead. Then the way back, `volee mission coordinate <mission> --back`: the workers are under the
lead again, the coordinator still runs (volee stops nobody), and the report of the second
worker reaches the lead. Proved by `volee ls --json`, `claude agents --json`, transcripts, the
brief file and git, never by what an agent says.

    VOLEE_JOURNEY_SANDBOXES=<folder> python3 journeys/mission_grows.py
"""
import glob
import json
import os

import common as C
import journey as J
from common import listed, state
from lead_report import received, rests


def told(agent, needle):
    """How many times `agent` was given words with `needle`: a turn, or a hook's context."""
    count = 0
    for entry in agent.transcript():
        if entry.get("type") == "user":
            text = json.dumps((entry.get("message") or {}).get("content") or "")
        elif (entry.get("type") == "attachment"
              and (entry.get("attachment") or {}).get("type") == "hook_additional_context"):
            text = json.dumps(entry["attachment"])
        else:
            continue
        count += needle in text.replace("\\", "")
    return count


def run(j, itself=False):
    """`itself`: the practice is set to "volee looks after it" by its name, and the launch of
    the second worker starts the coordinator in the same go."""
    sandbox = j.sandbox.path
    git = j.sandbox.git
    lead, first, second = j.prefix + "-chief", j.prefix + "-w1", j.prefix + "-w2"
    coordinator = first + "-coordinator"
    marks = os.path.join(j.workdir, "marks")
    os.makedirs(marks)
    practice = ('{ position = "propose", apart = { coordinator_worth = "look_after" } }'
                if itself else '"propose"')
    j.config("agents = { poll_interval = 2 },\n  reports = { wake = true },\n"
             "  practice = " + practice + ",\n")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))

    def claude(session_id):
        every = j.claude_sessions(unfiltered=True)
        return next((s for s in every if s.get("sessionId") == session_id), {})

    def parent(name):
        return (listed(j).get(name) or {}).get("parent")

    # ---- a lead, and a mission of one worker that nobody coordinates -----------------------
    task = ("Reply with the single word ready and end your turn, without doing anything. When "
            "volee gives you a report, reply with the single word noted and end your turn: launch "
            "nothing, write to nobody, ask nobody, and never end a turn with a question.")
    done = j.run([j.binary, "launch", "lead", lead, task, "--model", "haiku", "--effort", "low"],
                 cwd=sandbox)
    j.require("the person starts a lead: it runs in the background",
              done.returncode == 0 and "background" in done.stdout.lower(),
              (done.stdout[:300], done.stderr[:300]))
    found = j.wait(lambda: listed(j).get(lead), 180, 2)
    j.require("volee lists the lead", found, sorted(map(str, listed(j))))
    chief = J.Agent(j, lead, found["session_id"], None)
    j.ids.append(chief.session_id)
    j.require("the lead rests", rests(j, lead), state(listed(j).get(lead)))
    as_lead = dict(j.env, CLAUDE_CODE_SESSION_ID=chief.session_id)

    def work(name, go):
        return ("Run exactly this one Bash command in the foreground, with a timeout of 600000 "
                "ms: until [ -f {marks}/{go} ]; do sleep 2; done . Then create the file "
                "trials/{0}.txt containing ok, run git add trials/{0}.txt and git commit -m "
                "'feat: add {0}', then end your turn. Never change trials/notes.txt, which both "
                "agents of this mission read. Launch nothing and write to nobody."
                ).format(name, marks=marks, go=go)

    said = {}

    def launch(name, go, *more, env=as_lead):
        done = j.run([j.binary, "launch", "worker", sandbox, name, work(name, go),
                      "--model", "haiku", "--effort", "low", *more], env=env, cwd=sandbox)
        j.require("the lead launches the worker " + name, done.returncode == 0,
                  (done.stdout[:300], done.stderr[:300]))
        said[name] = done.stdout
        under = j.wait(lambda: listed(j).get(name), 180, 2)
        j.require("volee lists " + name, under, sorted(map(str, listed(j))))
        j.ids.append(under["session_id"])
        j._write_allowed()
        return J.Agent(j, name, under["session_id"], None)

    one = launch(first, "go1")
    j.check("the first worker is under the lead: its mission has no coordinator",
            j.wait(lambda: parent(first) == chief.session_id, 60, 2), parent(first))
    pid = j.wait(lambda: claude(one.session_id).get("pid"), 60, 2)
    j.require("Claude Code runs the first worker", pid, claude(one.session_id))
    j.check("one agent: nothing is proposed", not ui.sees("advice:", timeout=10),
            ui.screen()[:400])

    # ---- a second agent whose task names the same file: the advice, with the fact ----------
    before = {s.get("sessionId") for s in j.claude_sessions(unfiltered=True)}
    # By itself, the daemon wants to know for sure who asks: the person here, since a
    # journey only names the lead in the environment and is not its process.
    two = launch(second, "go2", "--mission", first, env=j.env if itself else as_lead)
    if itself:
        before.add(two.session_id)
        j.say("the launch of the second worker said: " + said[second].strip()[-600:])
        j.check("the launch that makes the mission grow says that a coordinator starts",
                coordinator in said[second], said[second][-600:])
    else:
        j.check("two tasks name the same file: a coordinator is proposed, and the row says "
                "which", ui.sees("advice:", "both name trials/notes.txt", timeout=90),
                ui.screen()[:600])
        ui.show("the advice in the row")
        ui.keys("!")
        j.check("!: the window says what the yes does",
                ui.sees("start a fresh coordinator above them", timeout=15), ui.screen()[:900])
        ui.show("the advice")
        before = {s.get("sessionId") for s in j.claude_sessions(unfiltered=True)}
        ui.keys("y")

    # ---- the yes: the interface starts the coordinator, and nobody is stopped --------------
    def new_session():
        for s in j.claude_sessions(unfiltered=True):
            if s.get("sessionId") not in before and s.get("name") == coordinator:
                return s
        return None
    started = j.wait(new_session, 240, 1)
    j.require("Claude Code lists a new background session with a name of its own", started,
              [(s.get("name"), s.get("sessionId")) for s in j.claude_sessions(unfiltered=True)])
    above = J.Agent(j, coordinator, started["sessionId"], None)
    j.ids.append(above.session_id)
    j._write_allowed()
    j.require("volee lists the coordinator", j.wait(
        lambda: (listed(j).get(coordinator) or {}).get("session_id") == above.session_id, 180, 2),
        sorted(map(str, listed(j))))
    j.check("both workers are under it", j.wait(
        lambda: parent(first) == above.session_id and parent(second) == above.session_id, 90, 2),
        (parent(first), parent(second)))
    j.check("and it is under the lead", j.wait(
        lambda: parent(coordinator) == chief.session_id, 60, 2), parent(coordinator))
    j.check("the first worker was never stopped: same session, same process",
            (listed(j).get(first) or {}).get("session_id") == one.session_id
            and claude(one.session_id).get("pid") == pid,
            ((listed(j).get(first) or {}).get("session_id"), claude(one.session_id).get("pid"), pid))
    briefs = glob.glob(os.path.join(j.state_dir, "briefs", first + "-*.md"))
    def text(path):
        with open(path, encoding="utf-8") as file:
            return file.read()
    missing = []
    brief = next((text(p) for p in briefs if "Handover of the mission" in text(p)), "")
    j.check("the brief it starts with holds the handover, whole: both workers, what each was "
            "asked, and that nobody was stopped",
            not (missing := [word for word in (
                "You are the coordinator of the mission", first, second, "It was asked:",
                "Its agents were not stopped", "## Questions that wait") if word not in brief]),
            (len(briefs), missing, brief[brief.find("# Handover"):][:2500]))
    j.check("it starts on the handover, not on a task",
            j.wait(lambda: told(above, "Read the handover in your instructions") == 1, 120, 2),
            [e.get("type") for e in above.transcript()[:6]])
    j.require("the coordinator rests", rests(j, coordinator), state(listed(j).get(coordinator)))
    j.check("the lead was given nothing by that", not received(chief, first))

    # ---- the next report of the first worker reaches the coordinator ----------------------
    with open(os.path.join(marks, "go1"), "w", encoding="utf-8"):
        pass
    j.require("the first worker goes on and commits", j.wait(
        lambda: "feat: add " + first in git("log", "--all", "--format=%s").stdout.splitlines(),
        300, 2), git("log", "--all", "--oneline", "-5").stdout)
    j.check("it was told once, at its next step, whom it reports to", j.wait(
        lambda: told(one, "has a coordinator now") == 1, 120, 2),
        told(one, "has a coordinator now"))
    j.check("its report reaches the coordinator", j.wait(
        lambda: received(above, first), 300, 2), (listed(j).get(coordinator) or {}).get("report"))
    j.check("and not the lead", not received(chief, first), received(chief, first))
    j.require("the coordinator rests again", rests(j, coordinator),
              state(listed(j).get(coordinator)))

    # ---- the way back ----------------------------------------------------------------------
    back = j.volee("mission", "coordinate", first, "--back")
    j.check("the way back is one command, and says what it did",
            back.returncode == 0 and "is again under" in back.stdout,
            (back.stdout[:400], back.stderr[:400]))
    j.say("the way back: " + back.stdout.strip()[:400])
    j.check("the workers are under the lead again", j.wait(
        lambda: parent(first) == chief.session_id and parent(second) == chief.session_id, 90, 2),
        (parent(first), parent(second)))
    # The first worker ended its turn since: its process is Claude Code's to keep or not.
    j.check("volee stopped nobody: the coordinator still runs, and the worker at work",
            claude(above.session_id).get("pid") and claude(two.session_id).get("pid"),
            (claude(above.session_id), claude(two.session_id)))
    again = j.volee("mission", "coordinate", first, "--back")
    j.check("a second way back is refused: there is nothing to go back to",
            again.returncode != 0 and "nothing" in again.stderr, again.stderr[:300])
    if itself:
        # ---- a start that fails for real: no claude that runs ------------------------------
        broken = os.path.join(j.workdir, "broken")
        os.makedirs(broken)
        with open(os.path.join(broken, "claude"), "w", encoding="utf-8") as file:
            file.write("#!/bin/sh\necho 'claude: cannot start' >&2\nexit 1\n")
        os.chmod(os.path.join(broken, "claude"), 0o755)
        env = dict(j.env, PATH=broken + os.pathsep + j.env["PATH"])
        failed = j.run([j.binary, "mission", "coordinate", first], env=env, cwd=sandbox)
        j.say("a start that fails: " + (failed.stdout + failed.stderr).strip()[:600])
        j.check("a coordinator that cannot start is said, and the command fails",
                failed.returncode != 0, (failed.stdout[:400], failed.stderr[:400]))
        show = j.volee("mission", "show", first, "--json")
        j.check("the mission is given back at once: nobody is awaited, the workers are under "
                "the lead", j.wait(
                    lambda: parent(first) == chief.session_id
                    and parent(second) == chief.session_id, 30, 2)
                and coordinator + "-2" not in listed(j),
                (parent(first), parent(second), show.stdout[:300]))
        retry = j.volee("mission", "coordinate", first, "--back")
        j.check("and there is nothing to go back to",
                retry.returncode != 0 and "nothing" in retry.stderr, retry.stderr[:300])
    with open(os.path.join(marks, "go2"), "w", encoding="utf-8"):
        pass
    j.require("the second worker goes on and commits", j.wait(
        lambda: "feat: add " + second in git("log", "--all", "--format=%s").stdout.splitlines(),
        300, 2), git("log", "--all", "--oneline", "-5").stdout)
    j.check("its report reaches the lead", j.wait(
        lambda: received(chief, second), 300, 2), (listed(j).get(lead) or {}).get("report"))
    j.check("and not the coordinator that was taken back", not received(above, second),
            received(above, second))
    j.check("it was told of the coordinator, then that it has none any more, once each",
            j.wait(lambda: told(two, "has no coordinator any more") == 1, 60, 2)
            and told(two, "has a coordinator now") <= 1,
            (told(two, "has a coordinator now"), told(two, "has no coordinator any more")))
    C.show(ui, "Journal")
    j.check("the Journal has the coordinator, with the way back, and the way back",
            ui.sees("gets a fresh coordinator", timeout=30)
            and ui.sees("is again under", timeout=30)
            and (not itself or ui.sees("by itself, as you set it", timeout=10)),
            ui.screen()[:1200])
    ui.show("the Journal")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("mission-grows", run, sandbox="alpha", description=__doc__)
