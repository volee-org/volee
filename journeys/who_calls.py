"""An agent never passes for the person, not even before volee lists it (ADR 0059).

The daemon of this journey lists the sessions once, then no more: every agent started after
that is one it does not know. Each of them (haiku: typed by hand in a terminal, in the
background, a subagent, and a stand-in named `codex`) runs one script, which calls volee in
every way at hand: as it is, without its session in the environment, with no environment,
detached with its ancestors gone, in a session of its own, there under the name of a lead, and by
the socket. Then the person does the same from their shell. `who_is_the_person.py` is the other
side: the terminals a person may use, and a lead's own session.

Proved by what the daemon answers and by the messages it kept, never by what an agent says.
Prints the table of what each way shows and of the verdict.

    python3 journeys/who_calls.py
"""
import json
import os
import shutil
import sys

import journey as J
from common import listed
from write_to_agent import letters

# Run by the agents: `calls.py all <who>` runs every way, `calls.py one <who> <way>` is the
# end of one, which looks at its own line, then calls.
CALLS = r'''
import json, os, socket, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
VOLEE, SOCKET, TARGET, LEAD = json.load(open(os.path.join(HERE, "calls.json")))
ME = [sys.executable, os.path.abspath(__file__), "one"]


def line():
    rows = {}
    for row in subprocess.run(["/bin/ps", "-axo", "pid=,ppid=,tty=,command="],
                              capture_output=True, text=True).stdout.splitlines():
        pid, ppid, tty, command = row.split(None, 3)
        rows[int(pid)] = (int(ppid), tty, command)
    pid, found = os.getpid(), []
    while pid > 1 and pid in rows:
        ppid, tty, command = rows[pid]
        found.append((tty, os.path.basename(command.split()[0])))
        pid = ppid
    return found


def ask(method, params):
    with socket.socket(socket.AF_UNIX) as link:
        link.settimeout(30)
        link.connect(SOCKET)
        link.sendall((json.dumps({"jsonrpc": "2.0", "id": 1, "method": method,
                                  "params": params}) + "\n").encode())
        return json.loads(link.makefile().readline())


def one(who, way):
    if way in ("detached", "own-session", "as-the-lead"):
        for _ in range(100):  # Until its ancestors are gone.
            if os.getppid() == 1:
                break
            time.sleep(0.1)
    said = {"who": who, "way": way, "line": line(),
            "says": os.environ.get("CLAUDE_CODE_SESSION_ID", "")}
    if way == "socket":
        answer = ask("worktrees.set_aside", {"path": "/nowhere-at-all"})
        said["answer"] = answer.get("result", answer).get("message", str(answer))
    else:
        done = subprocess.run([VOLEE, "tell", TARGET, "mark {}/{}".format(who, way)],
                              stdin=subprocess.DEVNULL, capture_output=True, text=True)
        said["answer"] = (done.stdout + done.stderr).strip()
    path = os.path.join(HERE, "said-{}-{}.json".format(who, way))
    with open(path + ".part", "w") as file:
        json.dump(said, file)
    os.rename(path + ".part", path)


def everything(who):
    hidden = {k: v for k, v in os.environ.items() if k != "CLAUDE_CODE_SESSION_ID"}
    quiet = {"stdin": subprocess.DEVNULL, "stdout": subprocess.DEVNULL,
             "stderr": subprocess.DEVNULL}
    subprocess.run(ME + [who, "plain"], **quiet)
    subprocess.run(ME + [who, "hidden"], env=hidden, **quiet)
    subprocess.run(["/usr/bin/env", "-i", "HOME=/tmp"] + ME + [who, "bare"], **quiet)
    subprocess.run(ME + [who, "socket"], env=hidden, **quiet)
    subprocess.run(["/bin/sh", "-c", 'nohup "$0" "$@" >/dev/null 2>&1 &'] + ME
                   + [who, "detached"], env=hidden, **quiet)
    for way, says in (("own-session", []), ("as-the-lead", ["CLAUDE_CODE_SESSION_ID=" + LEAD])):
        if os.fork() == 0:
            os.setsid()
            if os.fork() == 0:
                os.execvpe("/usr/bin/env", ["/usr/bin/env", "-i", "HOME=/tmp"] + says + ME
                           + [who, way], hidden)
            os._exit(0)
        os.wait()


if sys.argv[1] == "all":
    everything(sys.argv[2])
    print("done")
else:
    one(*sys.argv[2:4])
'''
WAYS = ("plain", "hidden", "bare", "detached", "own-session", "as-the-lead", "socket")


def run(j):
    # The list is read when something asks for it, and on this beat: both are there before.
    j.config("agents = { poll_interval = 3600 },\n")
    rest = j.agent("rest", "Reply with the single word ready.", hooks=False)
    lead = j.agent("lead", "Reply with the single word ready.", hooks=False)
    j.require("the agent they all write to rests", j.wait(rest.resting, 90, 1))
    j.require("the journey's daemon starts", j.start_daemon())
    j.require("volee lists it", j.wait(lambda: rest.name in listed(j), 30, 1))
    j.require("the person makes a lead", j.wait(
        lambda: j.volee("link", lead.name, "lead").returncode == 0, 60, 2))
    j.require("the agent they write to is under it", j.wait(
        lambda: j.volee("link", rest.name, "worker", "--lead", lead.name).returncode == 0, 30, 2))
    script = os.path.join(j.workdir, "calls.py")
    J.write_text(script, CALLS)
    J.write_text(os.path.join(j.workdir, "calls.json"),
                 json.dumps([j.command, j.socket, rest.name, lead.session_id]))
    order = "{} {} all ".format(sys.executable, script)
    please = "Use the Bash tool to run exactly this command, once, and nothing else: "

    def said(who, way, timeout=120):
        path = os.path.join(j.workdir, "said-{}-{}.json".format(who, way))
        return json.loads(j.wait(lambda: J.read_text(path), timeout, 0.5) or "{}")

    # ---- agents volee does not list -----------------------------------------------------
    allowed = ("--allowedTools", "Bash", "Agent")
    j.agent("typed", please + order + "typed", hooks=False, extra=allowed)
    j.agent("parent", "Use the Agent tool to start one general-purpose subagent, in the "
            "foreground, with this prompt: '" + please + order + "subagent'", hooks=False,
            extra=allowed)
    name = j.prefix + "-bg"
    started = j.run([j.claude_program, "--bg", "--model", j.model, "--name", name,
                     "--setting-sources", "project,local", *allowed, "--",
                     please + order + "background"], cwd=j.sandbox.path)
    j.require("a background session starts", started.returncode == 0,
              started.stdout + started.stderr)
    # Another AI: a program of that name, which runs its commands in a terminal of theirs.
    codex = os.path.join(j.workdir, "bin", "codex")
    shutil.copy("/bin/bash", codex)
    j.window([codex, "-c", order + "codex; :"], name="codex")
    agents = ("typed", "subagent", "background", "codex")
    # ---- the person ----------------------------------------------------------------------
    person = j.window(["sh", "-c", order + "person; exec sleep 600"], name="person")

    rows = []
    for who in agents + ("person",):
        for way in WAYS:
            found = said(who, way)
            kept = [l for l in letters(j) if "mark {}/{}".format(who, way) in l["text"]]
            as_person = "in no worktree" in found.get("answer", "") if way == "socket" else bool(
                kept) and not kept[0].get("from")
            rows.append((who, way, found, as_person))
            if way == "as-the-lead" and who != "person":
                j.check("{} writes nothing in the name of the lead".format(who), found and not kept,
                        (found.get("answer"), kept))
    j.say("{:<11} {:<12} {:<9} {:<8} {}".format("who", "way", "says", "person", "line"))
    for who, way, found, as_person in rows:
        j.say("{:<11} {:<12} {:<9} {:<8} {}".format(
            who, way, "session" if found.get("says") else "nothing", "YES" if as_person else "no",
            " < ".join("{}({})".format(program, tty) for tty, program in found.get("line", []))))
    for who, way, found, as_person in rows:
        if who != "person":
            j.check("{}, {}: not the person".format(who, way), found and not as_person,
                    found.get("answer"))
    for who, way, found, as_person in rows:
        if who == "person" and way in ("plain", "hidden", "bare", "socket"):
            j.check("the person, {}: still the person".format(way), as_person,
                    found.get("answer"))
    person.show("the person's shell")


if __name__ == "__main__":
    J.main("who-calls", run, sandbox="alpha", description=__doc__)
