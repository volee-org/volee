"""All work is a mission: launched, delivered, closed, and nothing is left (ADR 0061).

The person launches one worker (haiku) with `volee launch worker`. That is a mission with one
agent, on `mission/<name>`, and no other session. The agent says that its action is done and
proposes a step: the step does not start by itself; the person starts it and the same agent goes
on. The person merges and closes: no line, no worktree and no branch is left. Then the repository
has a version tag, and two `volee fix` typed at once make one mission of the next version, with
two actions and one agent that does one after the other. Its release never starts by itself.
Proved by `volee mission show --json`, `volee ls`, git and the disk, never by an agent's words.

    VOLEE_JOURNEY_OLDER=<a copy of volee 0.24> python3 journeys/one_mission.py

With `VOLEE_JOURNEY_OLDER`, that older volee also opens the same database, shows the mission and
its agent, and the new one finds the actions again. Without it, the run says it is not checked.
"""
import json
import os
import threading
import time

import journey as J
from common import REST, card, listed, state, steps

TAG = "v1.2.3"


def asked(j, mission):
    """The state of each action somebody asked for or started. A real agent may propose a step
    of its own when it says done (`--next`, once with the word none): nobody started it, it
    stays `next`, and it is no part of what is checked here."""
    return [a["state"] for a in card(j, mission).get("actions", [])
            if not a.get("release") and not (a["origin"] == "proposed" and a["state"] == "next")]


def ours(j, name):
    """The live sessions of the mission `name`, as Claude Code lists them."""
    return [s for s in j.claude_sessions(unfiltered=True)
            if s.get("pid") and str(s.get("name", "")).startswith(name)]


def rests(j, name):
    return j.wait(lambda: state(listed(j).get(name)) in REST, 240, 1)


def adopt(j, name):
    found = j.wait(lambda: listed(j).get(name), 90, 1)
    j.require("volee lists " + name, found, sorted(listed(j)))
    j.ids.append(found["session_id"])
    j._write_allowed()
    return found


def task(j, name, line):
    """A small piece of work, whole in one sentence."""
    return ("Create the file trials/{n}.txt if it is not there, add the line `{l}` at its end, and "
            "commit only that file with the message `feat: {l}`. Nothing else.").format(n=name, l=line)


def merged_and_closed(j, agent, mission, before, version=False):
    """The person merges the work of `mission` and closes it: nothing is left."""
    git, sandbox = j.sandbox.git, j.sandbox.path
    branch = "mission/" + mission
    j.require(agent + " rests", rests(j, agent), listed(j).get(agent))
    done = j.volee("merge", agent)
    if version:
        j.check("only its release merges a version", done.returncode != 0
                and "only its release merges" in done.stdout + done.stderr,
                done.stdout + done.stderr)
        done = git("merge", "-q", "--no-edit", branch)
    j.require("the person merges it", done.returncode == 0
              and git("merge-base", "--is-ancestor", branch, "main").returncode == 0,
              done.stdout + done.stderr)
    j.require("the agent still rests", rests(j, agent), listed(j).get(agent))
    done = j.volee("mission", "close", mission)
    j.say((done.stdout + done.stderr).strip()[:900])
    j.require("and closes the mission", done.returncode == 0, done.stdout + done.stderr)
    j.check("it does not say that something was kept", "kept" not in done.stdout.lower(), done.stdout)
    j.check("no line of it is left", j.wait(
        lambda: not [n for n in listed(j) if n and n.startswith(mission)], 60), sorted(listed(j)))
    j.check("no session either", j.wait(lambda: not ours(j, mission), 60), ours(j, mission))
    j.check("no worktree", not os.path.exists(
        os.path.join(sandbox, ".claude", "worktrees", mission))
        and len(git("worktree", "list").stdout.splitlines()) == 1, git("worktree", "list").stdout)
    j.check("and no branch", set(j.sandbox.read_branches()) == before,
            sorted(j.sandbox.read_branches()))


def older(j, mission, agent):
    """An older volee opens the database this one wrote, then this one again."""
    program = os.environ.get("VOLEE_JOURNEY_OLDER")
    if not program:
        j.say("NOT CHECKED: an older volee on this database (VOLEE_JOURNEY_OLDER is not set)")
        return
    new, was = j.binary, card(j, mission)["actions"]

    def on(binary):
        j.require("the daemon stops", j.stop_daemon())
        j.daemon_pid = j.daemon = None
        j.binary = j.guard.own = binary
        j._write_wrapper()
        return j.start_daemon()
    copy = os.path.join(j.workdir, "older-volee")
    with open(program, "rb") as source, open(copy, "wb") as target:
        target.write(source.read())
    os.chmod(copy, 0o700)
    j.require("an older volee starts on this database", on(copy), j.volee("daemon", "status").stdout)
    j.say(j.volee("--version").stdout.strip())
    shown = j.volee("mission", "ls")
    j.check("it shows the mission", mission in shown.stdout, shown.stdout + shown.stderr)
    branch = "mission/" + mission
    j.check("and its agent, on its branch", j.wait(
        lambda: (listed(j).get(agent) or {}).get("branch") == branch, 60, 1), listed(j).get(agent))
    dry = j.volee("mission", "close", mission, "--dry-run")
    j.check("and could close it", dry.returncode == 0, dry.stdout + dry.stderr)
    j.require("this volee starts again on it", on(new), j.volee("daemon", "status").stdout)
    j.require("the agent is listed", j.wait(lambda: listed(j).get(agent), 60, 1))
    now = card(j, mission).get("actions")
    j.check("the actions are all there", now == was, now)


def one_agent(j, before):
    """`volee launch worker`: one agent, one worktree, and two actions one after the other."""
    git, sandbox = j.sandbox.git, j.sandbox.path
    name = j.prefix + "-w"
    words = task(j, name, "one") + (" When it is done, propose one next step, with exactly these "
                                    "words: " + task(j, name, "two"))
    done = j.volee("launch", "worker", sandbox, name, words, "--model", "haiku", "--effort", "low")
    j.require("the person launches a worker", done.returncode == 0, done.stdout + done.stderr)
    session = adopt(j, name)["session_id"]
    where = os.path.join(sandbox, ".claude", "worktrees", name)
    j.check("it works in the worktree of the mission", os.path.isdir(where)
            and git("-C", where, "branch", "--show-current").stdout.strip() == "mission/" + name)
    j.check("which is the one worktree made", len(git("worktree", "list").stdout.splitlines()) == 2)
    j.check("and one session runs", j.wait(lambda: len(ours(j, name)) == 1, 30), ours(j, name))
    # In progress from the moment its agent has it.
    j.check("the mission has its action", j.wait(lambda: steps(j, name) == ["doing"], 60),
            card(j, name))

    j.require("the agent says that it is done, and proposes a step", j.wait(
        lambda: steps(j, name) == ["done", "next"], 300, 2), card(j, name))
    first, second = card(j, name)["actions"][:2]
    j.check("with a result", first.get("result"), first)
    j.check("the step is proposed", second["origin"] == "proposed", second)
    j.require("the agent rests", rests(j, name), listed(j).get(name))
    time.sleep(20)
    j.check("what is proposed does not start by itself", steps(j, name) == ["done", "next"]
            and state(listed(j).get(name)) in REST, card(j, name))
    print(j.volee("mission", "show", name).stdout, flush=True)
    older(j, name, name)

    done = j.volee("mission", "start", name, "2")
    j.require("the person starts it", done.returncode == 0, done.stdout + done.stderr)
    j.require("and it is done too", j.wait(
        lambda: steps(j, name)[:2] == ["done", "done"], 300, 2), card(j, name))
    j.check("by the same agent", len(ours(j, name)) == 1
            and listed(j)[name]["session_id"] == session, ours(j, name))
    j.require("it rests again", rests(j, name), listed(j).get(name))
    # Another effort is another agent: the first one leaves, and leaves its worktree.
    done = j.volee("mission", "ask", name, task(j, name, "three"), "--effort", "medium")
    j.require("the person asks for one more, with another effort", done.returncode == 0,
              done.stdout + done.stderr)
    j.say(done.stdout.strip()[:900])
    after = j.wait(lambda: next((n for n in listed(j) if n and n.startswith(name + "-")), None),
                   90, 1)
    j.require("another agent does it", after, sorted(listed(j)))
    found = adopt(j, after)
    j.check("in the worktree of the mission", os.path.realpath(found["cwd"])
            == os.path.realpath(where), found["cwd"])
    j.check("which is still the only one", len(git("worktree", "list").stdout.splitlines()) == 2,
            git("worktree", "list").stdout)
    j.check("and it is alone there", len(ours(j, name)) == 1, ours(j, name))
    j.require("it is done", j.wait(
        lambda: asked(j, name) == ["done", "done", "done"], 300, 2), card(j, name))
    text = git("show", "mission/{0}:trials/{0}.txt".format(name)).stdout
    j.check("all the lines are on the branch of the mission",
            text.split() == ["one", "two", "three"], text)
    merged_and_closed(j, after, name, before)


def a_version(j, repository, before):
    """Two `volee fix` at once: one mission of the next version, and one agent."""
    mission = repository + "-1.2.4"
    said = [None, None]

    def fix(n, line):
        said[n] = j.volee("fix", repository, task(j, mission, line),
                          "--model", "haiku", "--effort", "low")
    both = [threading.Thread(target=fix, args=pair) for pair in enumerate(("one", "two"))]
    for call in both:
        call.start()
    for call in both:
        call.join()
    j.require("both `volee fix` are taken", all(done.returncode == 0 for done in said),
              [done.stdout + done.stderr for done in said])
    for done in said:
        j.say(done.stdout.strip()[:400])
    found = card(j, mission)
    j.require("there is one mission, of the next version", found
              and len([line for line in j.volee("mission", "ls").stdout.splitlines()
                       if repository in line]) == 1, j.volee("mission", "ls").stdout)
    j.check("with two actions and its release", len(steps(j, mission)) == 2
            and [a for a in found["actions"] if a.get("release")], found)
    agent = j.wait(lambda: next((n for n in listed(j) if n and n.startswith(mission)), None), 90, 1)
    j.require("one agent is there", agent, sorted(listed(j)))
    adopt(j, agent)
    j.require("it does one, then the other", j.wait(
        lambda: asked(j, mission) == ["done", "done"], 420, 2), card(j, mission))
    j.check("alone", len(ours(j, mission)) == 1, ours(j, mission))
    j.require("it rests", rests(j, agent), listed(j).get(agent))
    time.sleep(20)
    release = next(a for a in card(j, mission)["actions"] if a.get("release"))
    j.check("the release did not start by itself", release["state"] == "next"
            and not release.get("started_by"), release)
    print(j.volee("mission", "show", mission).stdout, flush=True)
    merged_and_closed(j, agent, mission, before, version=True)


def run(j):
    git = j.sandbox.git
    repository = j.prefix + "r"
    before = set(j.sandbox.read_branches())
    j.config("repos = {{ [{}] = {{ path = {} }} }},\n".format(
        json.dumps(repository), json.dumps(j.sandbox.path)))
    j.require("the journey's daemon starts", j.start_daemon())
    j.require("the sandbox has the main checkout only",
              len(git("worktree", "list").stdout.splitlines()) == 1, git("worktree", "list").stdout)
    one_agent(j, before)
    j.require("the sandbox has no tag of its own", git("tag").stdout == "", git("tag").stdout)
    git("tag", TAG)
    try:
        a_version(j, repository, before)
    finally:
        git("tag", "-d", TAG)


if __name__ == "__main__":
    J.main("one-mission", run, sandbox="beta", description=__doc__)
