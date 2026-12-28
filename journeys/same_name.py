"""A session of the person is never taken for an agent volee launched, whatever its name (ADR 0015).

One real worker, launched in the background (haiku) while Claude Code does not list its session: a
`claude` in front of the real one answers `agents --json` with an empty list, for the command that
launches only. Then a real session of the person, of the same name, in the same folder.
- late: the launch wrote the short id Claude Code gave: the worker has its role once it is listed,
  and the session of the person has none.
- lost: nothing was written of which session came, as when the daemon was gone. Neither of the two
  has a role; both say that they may be the worker; the settings of neither change; the person
  links the right one, and it alone is the worker again.
- count: how many of COUNT (5) launches wrote the whole id of their session at once. A measure.
Proved by `volee ls --json`, `volee tune` and the records on the disk.

    python3 journeys/same_name.py --volee <binary>
    CASES=late,lost,count python3 journeys/same_name.py --volee <binary>
"""
import json
import os
import sqlite3
import time

import journey as J

TASK = "Reply with the single word ready. Launch nothing."
CASES = "late,lost,count"


def database(j, write=False):
    path = "file:" + os.path.join(j.state_dir, "volee.db") + ("" if write else "?mode=ro")
    return sqlite3.connect(path, uri=True, timeout=10)


def record(j, name, stopped=False):
    """The launch of the worker `name`, as the daemon wrote it, or None. Its mission has the same
    name. With the daemon stopped, the database only opens for writing (its log is folded in)."""
    store = database(j, write=stopped)
    try:
        every = [json.loads(b) for (b,) in store.execute(
            "SELECT body FROM launch_records WHERE closed_at IS NULL")]
    finally:
        store.close()
    return next((r for r in every if r.get("name") == name and r.get("kind") == "worker"), None)


def called(j, name):
    """The agents volee lists under `name`, by session: two may have it."""
    try:
        data = json.loads(j.volee("ls", "--json").stdout or "[]")
    except json.JSONDecodeError:
        return {}
    return {a["session_id"]: a for a in data if a.get("name") == name}


def role(agent):
    return (agent.get("place"), agent.get("mission"), agent.get("launch"))


def allow(j, session):
    if session not in j.ids:
        j.ids.append(session)
        j._write_allowed()


def not_listed(j):
    """The environment of a client whose `claude agents --json` shows nothing yet."""
    folder = os.path.join(j.workdir, "late")
    if not os.path.isdir(folder):
        os.makedirs(folder)
        path = os.path.join(folder, "claude")
        J.write_text(path, '#!/bin/sh\nif [ "$1" = agents ]; then echo "[]"; exit 0; fi\n'
                           'exec "{}" "$@"\n'.format(j.claude_program))
        os.chmod(path, 0o755)
    return dict(j.env, PATH=folder + os.pathsep + j.env["PATH"])


def started(j, name, known=()):
    """The running session called `name` that is none of `known`."""
    return j.wait(lambda: next((s for s in j.claude_sessions(unfiltered=True)
                                if s.get("name") == name and s.get("pid")
                                and s["sessionId"] not in known), None), 60, 0.5)


def pair(j, repo, name):
    """A worker whose session was not listed when it was launched, then one of the person."""
    done = j.run([j.binary, "launch", "worker", repo, name, TASK, "--model", "haiku",
                  "--effort", "low"], env=not_listed(j))
    j.require("a worker is launched", done.returncode == 0, done.stdout + done.stderr)
    ours = started(j, name)
    j.require("its session runs", ours)
    allow(j, ours["sessionId"])
    kept = record(j, name) or {}
    j.say("the launch wrote: session {}, short id {}".format(
        kept.get("session_id"), kept.get("short_id")))
    folder = j.wait(lambda: (called(j, name).get(ours["sessionId"]) or {}).get("cwd"), 60, 1) or repo
    done = j.run([j.claude_program, "--bg", "--name", name, "--model", "haiku", TASK], cwd=folder)
    mine = started(j, name, [ours["sessionId"]])
    j.require("a session of the person has the same name, in " + folder, mine,
              done.stdout + done.stderr)
    allow(j, mine["sessionId"])
    j.require("volee lists the two", j.wait(lambda: len(called(j, name)) == 2, 60, 1),
              list(called(j, name)))
    # Two rounds of the daemon.
    time.sleep(6)
    return ours["sessionId"], mine["sessionId"]


def late(j, repo):
    name = j.prefix + "-late"
    ours, mine = pair(j, repo, name)
    seen = called(j, name)
    j.check("late: the worker has its role", seen[ours].get("place") == "worker"
            and seen[ours].get("launch"), role(seen[ours]))
    j.check("late: the session of the person has none", seen[mine].get("place") == "own"
            and not seen[mine].get("launch") and not seen[mine].get("may_be"), role(seen[mine]))
    j.check("late: the whole id is written down", (record(j, name) or {}).get("session_id") == ours,
            record(j, name))


def lost(j, repo):
    name = j.prefix + "-lost"
    ours, mine = pair(j, repo, name)
    # As a client that could not reach the daemon after the start leaves it, and as every volee
    # before the short id did when the session was not listed in time.
    j.stop_daemon()
    body = record(j, name, stopped=True)
    j.require("lost: its launch is there", body)
    for key in ("short_id", "starts_at"):
        body.pop(key, None)
    body["session_id"] = None
    store = database(j, write=True)
    try:
        store.execute("UPDATE launch_records SET body = ? WHERE id = ?",
                      (json.dumps(body), body["id"]))
        store.commit()
    finally:
        store.close()
    j.require("lost: the daemon starts again", j.start_daemon())
    j.require("lost: volee lists the two", j.wait(lambda: len(called(j, name)) == 2, 60, 1))
    time.sleep(6)
    seen = called(j, name)
    j.say("lost: the agent {}, the session of the person {}".format(role(seen[ours]), role(seen[mine])))
    j.check("lost: the session of the person has no role", seen[mine].get("place") == "own"
            and not seen[mine].get("launch"), role(seen[mine]))
    j.check("lost: nor has the agent, which nothing proves", seen[ours].get("place") == "own",
            role(seen[ours]))
    j.check("lost: both say that they may be it", all(
        (a.get("may_be") or {}).get("launch") == body["id"] for a in seen.values()),
            [a.get("may_be") for a in seen.values()])
    for session in (ours, mine):
        done = j.volee("tune", session, "--effort", "high", "--yes")
        said = done.stdout + done.stderr
        j.check("lost: its settings do not change, and it says why and what to do",
                done.returncode != 0 and "nothing proves" in said and "with L" in said, said)
    linked = j.volee("link", ours, "worker", "--mission", body.get("mission") or name)
    j.require("lost: the person links the agent", linked.returncode == 0,
              linked.stdout + linked.stderr)
    j.wait(lambda: (called(j, name).get(ours) or {}).get("launch"), 30, 1)
    seen = called(j, name)
    j.check("lost: it is the worker again, with its launch", seen[ours].get("launch") == body["id"]
            and seen[ours].get("place") == "worker", role(seen[ours]))
    j.check("lost: the other is nothing to it any more", seen[mine].get("place") == "own"
            and not seen[mine].get("may_be"), (role(seen[mine]), seen[mine].get("may_be")))


def count(j, repo):
    many = int(os.environ.get("COUNT", "5"))
    whole = 0
    for n in range(many):
        name = "{}-count{}".format(j.prefix, n)
        done = j.volee("launch", "worker", repo, name, TASK, "--model", "haiku", "--effort", "low")
        j.require("launch {} of {}".format(n + 1, many), done.returncode == 0, done.stderr)
        # What the client wrote, unless the daemon completed it in between.
        whole += bool((record(j, name) or {}).get("session_id"))
        session = started(j, name)
        if session:
            allow(j, session["sessionId"])
            j.run([j.claude_program, "stop", session["id"]])
    j.say("MEASURE count: {} of {} launches had the whole id of their session at once".format(
        whole, many))


def run(j):
    repo = j.scratch_repository("alone")
    J.write_claude_json(j.claude_config, [j.workdir, repo])
    j.sandbox_path = repo
    j.config("agents = { poll_interval = 2 },\n")
    j.volee("repos", "add", repo)
    j.require("the journey's daemon starts", j.start_daemon())
    cases = {"late": late, "lost": lost, "count": count}
    for name in os.environ.get("CASES", CASES).split(","):
        j.say("######## " + name)
        try:
            cases[name](j, repo)
        except J.Stop:
            j.say(name + " stopped there; the next one starts")


if __name__ == "__main__":
    J.main("same-name", run, description=__doc__)
