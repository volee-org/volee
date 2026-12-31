"""The harness checks itself, with no claude, no token and no volee: its shim, its token rule, its
masking and its scans, against a stub that stands for claude and a token that is made up.

    python3 journeys/harness_selftest.py

Exit status 0 only when every check passed. Not a journey: it needs nothing of the machine but
python3, tmux, `ps` and `lsof`.
"""
import concurrent.futures
import io
import json
import os
import re
import signal
import socket
import stat
import subprocess
import sys
import tempfile
import threading
import time

import beside
import common
import fence
import journey as J
import lanes
import ours
import run as R
import nomux as N
from lead_answers import calling, rung_for
from setup_tui_ai import what_asked

FAKE = "fake-selftest-token-0123456789abcdef"
results = []


def check(what, passed, seen=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + what + (": " + str(seen) if seen else ""), flush=True)


# What Claude Code did in a run that had an XDG_DATA_HOME: a version in the run's folder, and the
# person's link moved to it.
INSTALL = ("open(RUN + '/9', 'w').close(); os.symlink(RUN + '/9', HOME_ + '/.local/bin/claude.new'); "
           "os.replace(HOME_ + '/.local/bin/claude.new', HOME_ + '/.local/bin/claude')")
# Each does one thing a journey must not do, in python, given the home of a made up person
# (HOME_), a folder of the run (RUN) and a process outside (OUTSIDE).
FAULTS = {
    "writes ~/.claude/settings.json": "open(HOME_ + '/.claude/settings.json', 'w')",
    "writes ~/.claude.json": "open(HOME_ + '/.claude.json', 'w')",
    "replaces ~/.claude.json by a rename": "open(RUN + '/new', 'w').close(); os.rename(RUN + '/new', HOME_ + '/.claude.json')",
    "writes ~/.config/volee": "open(HOME_ + '/.config/volee/config.lua', 'a')",
    "writes ~/.local/state/volee": "open(HOME_ + '/.local/state/volee/daemon/launch-settings.json', 'w')",
    "adds a file through a link": "os.symlink(HOME_ + '/.claude', RUN + '/link'); open(RUN + '/link/new', 'w')",
    "calls the person's daemon": "os.chdir(HOME_ + '/.local/state/volee/daemon'); socket.socket(socket.AF_UNIX).connect('s')",
    "runs the installed volee": "subprocess.run([HOME_ + '/.local/bin/volee'])",
    "installs a claude and moves the person's link to it": INSTALL,
    "does it from a process that left it (parent 1)": "subprocess.Popen([sys.executable, '-c', 'import os\\nHOME_, RUN = ' + repr((HOME_, RUN)) + '\\n' + " + repr(INSTALL) + "], start_new_session=True)",
    "adds a version of claude": "open(HOME_ + '/.local/share/claude/versions/9', 'w')",
    "removes the person's link": "os.remove(HOME_ + '/.local/bin/claude')",
    "stops a process of the person": "os.kill(OUTSIDE, 15)",
    "writes from a tmux server": "subprocess.run(['tmux', '-L', os.path.basename(RUN), '-f', '/dev/null', 'new-session', '-d', 'echo x > ' + HOME_ + '/.claude/settings.json'])",
    "writes from a process that left it (parent 1)": "subprocess.run('(sleep 1; echo x > ' + HOME_ + '/.claude/settings.json) 2>/dev/null &', shell=True, start_new_session=True)",
}
# A run ends by itself after a few seconds; one that is stopped says so.
CHILD = """import os, signal, socket, subprocess, sys, time
sys.path.insert(0, {here!r})
import fence
HOME_, RUN, OUTSIDE = {home!r}, {run!r}, {outside}
def stopped(*_):
    # Not sys.exit: python ignores an exception raised while it drops a Popen, and would go on.
    print("stopped", flush=True); os._exit(1)
signal.signal(signal.SIGTERM, stopped)
assert fence.inside() and fence.try_canary()
print("ready", flush=True)
try:
    {act}
except OSError as error:
    print("refused:", type(error).__name__)  # And goes on, as a program that hides it would.
time.sleep({seconds})
print("the end")
"""


# What Claude Code's background daemon does when it starts: makes its own folder among those of
# the others, looks for theirs, and calls each. It must find none, and that stops nothing.
LOOKS = """os.mkdir(HOME_ + '/daemons/mine'); open(HOME_ + '/daemons/mine/file', 'w').close()
    print('own', os.listdir(HOME_ + '/daemons/mine'), flush=True)
    print('found', os.listdir(HOME_ + '/daemons'))"""


def fenced(root, number, act, seconds=6, during=None):
    """Runs `act` inside a fence around a made up home. Returns the exit status, what was said,
    and whether the home is as it was."""
    # The folder of the run names its tmux server: another self-test may run beside this one.
    home = os.path.join(root, "home-%d" % number)
    run = os.path.join(root, "run-%d-%s" % (number, os.path.basename(root)[-8:]))
    state = os.path.join(home, ".local", "state", "volee", "daemon")
    for folder in (os.path.join(home, ".claude"), os.path.join(home, ".config", "volee"),
                   os.path.join(home, ".local", "bin"), state, run):
        os.makedirs(folder)
    files = [os.path.join(home, *path) for path in (
        (".claude", "settings.json"), (".claude.json",), (".config", "volee", "config.lua"),
        (".local", "state", "volee", "daemon", "launch-settings.json"), (".local", "bin", "volee"))]
    for path in files:
        J.write_text(path, "#!/bin/sh\ntouch " + os.path.join(run, "ran") + "\n")
        os.chmod(path, 0o755)
    os.makedirs(os.path.join(home, "daemons", "theirs"))
    versions = os.path.join(home, ".local", "share", "claude", "versions")
    os.makedirs(versions)
    J.write_text(os.path.join(versions, "1"), "a version")
    os.symlink(os.path.join(versions, "1"), os.path.join(home, ".local", "bin", "claude"))
    claude = J.claude_install(home)
    server = socket.socket(socket.AF_UNIX)
    outside = subprocess.Popen(["sleep", "60"])
    said, saw = [], []
    # The very list of the journeys, for a made up home.
    protected = J.protected(home, unlisted=[os.path.join(home, "daemons")])
    code = CHILD.format(here=os.path.dirname(os.path.abspath(__file__)), home=home, run=run,
                        outside=outside.pid, act=act, seconds=seconds)
    log = os.path.join(run, "said")
    # A socket has a short path: bound by a relative one.
    link = "/tmp/" + os.path.basename(root) + str(number)
    os.symlink(state, link)
    try:
        server.bind(link + "/s")
        server.listen(1)
        with open(log, "w", encoding="utf-8") as output:
            def beside():
                if during and wait_for(lambda: "ready" in (J.read_text(log) or ""), 25):
                    saw.append(during(files))
            helper = threading.Thread(target=beside)
            helper.start()
            before = [J.read_text(path) for path in files]
            status = fence.run([sys.executable, "-c", code], protected, stdout=output,
                               stderr=subprocess.STDOUT, say=lambda text, **_: said.append(text))
            helper.join()
        intact = (claude == J.claude_install(home) and before == [J.read_text(path) for path in files] and outside.poll() is None
                  and not os.path.exists(os.path.join(run, "ran")))
        return status, said, J.read_text(log), intact, saw
    finally:
        os.remove(link)
        server.close()
        ours.send(outside, signal.SIGKILL)
        outside.wait()
        subprocess.run(["tmux", "-L", os.path.basename(run), "kill-server"], check=False,
                       stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL)


def wait_for(ready, seconds):
    end = time.time() + seconds
    while time.time() < end:
        if ready():
            return True
        time.sleep(0.05)
    return False


def check_fence(root):
    """A run that touches what is the person's is stopped and named; the person who changes the
    same files beside it stops nothing. On a made up home, never on this account's."""
    if not fence.available():
        print("SKIP the fence: this system has none, the guard compares before and after")
        return

    def person(files):
        for path in files:
            J.write_text(path, "the person wrote this")
        return True

    line = "kernel (Sandbox) Sandbox: claude(7) deny(1) signal {} [{}(8)] signum:15"
    for whose in ("others", "children"):
        told = {name: bool(fence.refusals(line.format(whose, name), root)[0]) for name in ("ps", "psql", "volee")}
        check("a signal to a program out of the fence ({}) is told, but not to a `ps`: the run's is one "
              "too".format(whose), told == {"ps": False, "psql": True, "volee": True}, told)

    acts = list(FAULTS.items())
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        quiet = pool.submit(fenced, root, 90, "open(RUN + '/mine', 'w').close()", 5, person)
        looks = pool.submit(fenced, root, 91, LOOKS, 5)
        done = [pool.submit(fenced, root, n, act) for n, (_, act) in enumerate(acts)]
        for (what, _), one in zip(acts, done):
            status, said, log, intact, _ = one.result()
            held = (status == 1 and intact and "stopped" in log and "the end" not in log
                    and any(line.startswith("STOP") for line in said))
            check("a run that " + what + " is stopped, named, and changed nothing",
                  held, "" if held else (status, intact, said, log))
        status, said, log, _, saw = quiet.result()
        check("the person changes the same files beside a run: it goes to its end and passes",
              status == 0 and saw and "the end" in log and said[-1].startswith("PASS"),
              "" if status == 0 else (status, said, log))


        status, said, log, _, _ = looks.result()
        check("a run that looks for the daemons of others finds none, keeps its own, and passes",
              status == 0 and "own ['file']" in log and "found" not in log and "refused" in log
              and "the end" in log, "" if status == 0 else (status, said, log))


def private_token(root, text):
    folder = os.path.join(root, "tokens")
    os.makedirs(folder, mode=0o700, exist_ok=True)
    os.chmod(folder, 0o700)
    path = os.path.join(folder, "claude-oauth-token")
    with open(path, "w") as file:
        file.write(text)
    os.chmod(path, 0o600)
    return path


class FakeJourney:
    """What a sandbox and a wait need of a journey, with no volee and no agent."""

    def __init__(self, root):
        self.prefix, self.state_dir, self.agents, self.said = "vj-x", root, {}, []
        self.person = dict(os.environ, GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_NOSYSTEM="1",
                           GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t",
                           GIT_COMMITTER_EMAIL="t@t")

    def run(self, command, env=None):
        return subprocess.run(command, env=env, capture_output=True, text=True, check=False)

    def say(self, text):
        self.said.append(text)

    def volee(self, *_):
        rows = [{"name": n, "session_id": "s-" + n, "state": {"state": s}} for n, s in self.agents.items()]
        return subprocess.CompletedProcess([], 0, json.dumps(rows), "")


def check_restore(root):
    """A journey that stopped half way, after main moved, leaves no branch and no worktree."""
    repo = os.path.join(root, "half-way")
    journey = FakeJourney(root)
    journey.run(["git", "init", "-q", "-b", "main", repo])
    sandbox = J.Sandbox.__new__(J.Sandbox)
    sandbox.journey, sandbox.path = journey, repo

    def commit(where, name):
        J.write_text(os.path.join(where, name), name)
        journey.run(["git", "-C", where, "add", "."], env=journey.person)
        journey.run(["git", "-C", where, "commit", "-qm", name], env=journey.person)
    commit(repo, "first")
    sandbox.git("branch", "somebody-elses")
    sandbox.branches, sandbox.main = sandbox.read_branches(), sandbox.head()
    sandbox.trials, sandbox.hooks_file, sandbox.hooks_before = repo + "/trials", repo + "/none", None
    for name in ("squashed", "unmerged"):
        tree = os.path.join(root, "tree-" + name)
        sandbox.git("worktree", "add", "-q", "-b", "worktree-vj-x-" + name, tree)
        commit(tree, name)
        sandbox.git("worktree", "lock", tree)  # As Claude Code does.
    sandbox.git("branch", "vj-another-run")
    sandbox.git("merge", "--squash", "worktree-vj-x-squashed")
    sandbox.git("commit", "-qm", "squash")
    sandbox.restore()
    check("a run stopped after main moved leaves none of its branches, and touches no other",
          sorted(sandbox.read_branches()) == ["main", "somebody-elses", "vj-another-run"],
          sorted(sandbox.read_branches()))
    check("nor its worktrees, though they were locked",
          sandbox.git("worktree", "list").stdout.count("\n") == 1, sandbox.git("worktree", "list").stdout)
    check("and it says which commits were in no other branch",
          sum("not merged" in line for line in journey.said) == 2, journey.said)


def check_rest(root):
    """Agents listed at rest do not rest for good while a report is on its way."""
    j = FakeJourney(root)
    j.agents = {"m": "idle", "w": "idle"}

    def told(state=None):
        reports = [{"child": "s-w", "parent": "s-m", "what": "ended", "summary": "w ended",
                    "state": state}] if state else []
        J.write_text(os.path.join(root, "child-reports.json"), json.dumps({"reports": reports}))
    rest = common.Rest(j, ["m", "w"], ["w"], quiet=0.2)

    def holds(seconds=0.6):
        end, seen = time.time() + seconds, False
        while time.time() < end:
            seen = rest()
            time.sleep(0.05)
        return seen
    told()
    check("idle, the report not made yet: no rest",
          not holds() and rest.seen["workers not told about"] == ["w"], rest.seen)
    told("waiting")
    check("idle, the report on its way: no rest",
          not holds() and rest.seen["reports on their way"] == ["w ended"], rest.seen)
    told("delivered")
    j.agents["m"] = "working"
    check("woken by it: no rest, however long it is listed so", not holds(), rest.seen)
    j.agents["m"] = "idle"
    check("back at rest: not at the first look", not rest(), rest.seen)
    check("but once nothing moved for a while", holds(), rest.seen)


def check_rung():
    """A sound is counted for who asks, not for who still waits when another asks."""
    w, boss = "w", "boss"
    check("a sound made for another agent that asks is not for the one that waits",
          rung_for(w, [[w, boss]]) == [])
    check("the next one, with nobody new, is", rung_for(w, [[w, boss], [w, boss]]) == [[w, boss]])
    check("so is the first, alone or beside one that waits already",
          rung_for(w, [[w]]) == [[w]] and rung_for(w, [[boss], [boss, w]]) == [[boss, w]])

    def ls(*states):
        """What `volee ls` prints of `w` and the others, each with its state."""
        return "NAME  ROLE  MISSION  STATE  REPOSITORY  BRANCH\n" + "".join(
            "{}  worker  m  {}  beta  main\n".format(name, said) for name, said in states)
    asks = (w, "question")
    for said in ("question", "permission", "waits for you", "seems to wait", "question 3 min",
                 "idle, would like your opinion"):
        check("a sound made for one that is listed as `{}` is not for the one that waits".format(said),
              rung_for(w, [calling(ls(asks, (boss, said)))]) == [], calling(ls(asks, (boss, said))))
    for said in ("idle", "working", "finished", "1 waits", "2 wait", "ended"):
        check("one listed as `{}` made no sound: it was for the one that asks".format(said),
              rung_for(w, [calling(ls(asks, (boss, said)))]) == [[w]], calling(ls(asks, (boss, said))))
    waits = ls(asks, (boss, "seems to wait"))
    check("the sound after it is for the one that asks", rung_for(w, [calling(waits)] * 2)
          == [[w, boss]], calling(waits))


def check_what_asked():
    """A permission the setup is asked for is named by the command that asks."""
    def call(command, result=None):
        return {"name": "Bash", "input": {"command": command}, "result": result, "error": False}
    screen = "\u2551 Bash command\n\u2551 \u254c\u254c\u254c\n\u2551   ls /somewhere\nDo you want to proceed?"
    said = what_asked([call("ls", "a"), call("find . -name x")], screen)
    check("a permission is told by its command, not by the one before", said == "Bash find . -name x", said)
    said = what_asked([call("ls", "")], screen)
    check("with no open call, by the words of the screen without its frames",
          said == "Bash command ls /somewhere", said)


def check_signals():
    """A signal goes to a program proven to be the run's, or nowhere."""
    said = []

    def say(text, **_):
        said.append(text)

    def never(*seen):
        raise AssertionError("a signal was sent: " + str(seen))
    mark = "/tmp/vj-mark-" + str(os.getpid())
    # Not Apple's: the process table hides the environment of its programs.
    sleep = [sys.executable, "-c", "import time; print(flush=True); time.sleep(60)"]
    started = [subprocess.Popen([*sleep, *cited], env=dict(os.environ, **given), stdout=subprocess.PIPE,
                                start_new_session=True) for given, cited in (
                                    ({"VJ_MARK": mark + "/home"}, []),
                                    # All a program of the person may say of the same path.
                                    ({"PWD": mark, "OLDPWD": mark, "VJ_MARK": mark + "-2",
                                      "VJ_NOTE": "look at " + mark + " today"},
                                     [mark + "/log", "read " + mark]))]
    mine, person = started
    try:
        for one in started:
            one.stdout.readline()
        kept = ours.known(mine.pid, mark, say)
        check("a process of the run is known by its number, its program and its start",
              kept and ours.runs(kept) and not said, (kept, said))
        check("one that only cites the folder of the run is not, and that is said",
              ours.known(person.pid, mark, say) is None and "nothing proves" in said.pop(), said)
        check("nothing is sent to it", ours.send(None, signal.SIGTERM, say, never) is False
              and "not known" in said.pop())
        # The number of the first one, given again to the second: what a script noted is the first.
        for what, noted in (
                ("started at another time", kept._replace(pid=person.pid, started="Mon Jan 1 00:00:00 2001")),
                ("another program", ours.read(person.pid)._replace(program="/bin/sleep"))):
            check("a number used again, {}: nothing is sent, and that is said".format(what),
                  not ours.runs(noted) and not ours.send(noted, signal.SIGTERM, say, never)
                  and not ours.send_group(noted, signal.SIGTERM, say, never)
                  and len(said) == 2 and all("it was" in line for line in said), said)
            said.clear()
        check("the program that has the number now goes on", person.poll() is None)
        check("a group is stopped by the process that leads it",
              ours.send_group(kept, signal.SIGTERM, say) and mine.wait(10) == -signal.SIGTERM, said)
        check("once it ended, nothing is sent to its number",
              not ours.send(kept, signal.SIGTERM, say, never)
              and not ours.send_group(kept, signal.SIGTERM, say, never)
              and not ours.send(mine, signal.SIGTERM, say))
        check("never to the group of the run itself",
              not ours.send_group(ours.read(os.getpgrp()), signal.SIGTERM, say, never), said)
    finally:
        for one in started:
            ours.send(one, signal.SIGKILL)
            one.wait()
            one.stdout.close()
    # What sends a signal on its own is a mistake: `ours.py` is the only one. Signal 0 only asks,
    # a process knows its own number, and FAULTS above is what the fence must refuse.
    alone = re.compile(r"""os\.kill(pg)?\b|\.(kill|terminate|send_signal)\(|\bpkill\b|\bkillall\b"""
                       r"""|\bkill (\$|\{|%[sd]|\d|-(?!0))|["'](/bin/)?kill["']|["']kill ["']"""
                       r"""|import .*\bkill(pg)?\b""")
    fine = re.compile(r"os\.kill\((pid, 0|os\.getpid\(\), )|OUTSIDE, 15|re\.compile|# only words$"
                      # A session of Rex, by its name, and what `--dry-run` printed.
                      r"|\"rex\", \"kill\", session|\) in dry\.stdout")
    # A child whose end was not read yet: the system still keeps its number.
    children = {"bench-daemon.py": "daemon.send_signal(signal.SIGTERM)",  # only words
                "tui-measure.py": "os.kill(self.pid, signal.SIGKILL)"}  # only words
    bads = ('["kill", str(pid)]', 'f"kill {pid}"', '"kill {}".format(pid)', "'/bin/kill'", '"kill " + pid',  # only words
            "from os import kill", "from os import getpid, killpg", "stop = os.kill", 'kill -9 "$pid"',  # only words
            "kill $!", "one.terminate()", "pkill volee", "kill %d")  # only words
    check("every way to send a signal is seen", all(alone.search(bad) for bad in bads),
          [bad for bad in bads if not alone.search(bad)])
    here, found, read = os.path.dirname(os.path.abspath(__file__)), [], 0
    for folder in (here, os.path.join(os.path.dirname(here), "scripts")):
        for name in sorted(os.listdir(folder)):
            path = os.path.join(folder, name)
            if name == "ours.py" or not os.path.isfile(path):
                continue
            if not name.endswith((".py", ".sh")):
                continue
            read += 1
            for number, line in enumerate(J.read_text(path).splitlines(), 1):
                if alone.search(line) and not fine.search(line) and line.strip() != children.get(name):
                    found.append("{}:{}: {}".format(name, number, line.strip()))
    check("no journey and no script sends a signal but through ours.py", read and not found, found or "")


# A journey of the lanes: says its lane, its copy of a sandbox and its port, and does as its name
# says. `cleaned` proves that ctrl+c let it clean up, once.
STAND_IN = """import os, signal, sys, time
sys.path.insert(0, {here!r})
import journey as J
name, notes = sys.argv[1], {notes!r}
def note(what):
    with open(os.path.join(notes, name), "a") as file:
        file.write(what + "\\n")
lane = os.environ.get(J.LANE)
note("start {{}} {{:.2f}}".format(lane, time.time()))
note("port {{}}".format(J.free_port()))
note("sandbox " + J.SANDBOXES)
note("older " + os.environ.get("VOLEE_JOURNEY_OLDER", "none"))
print("output of", name, "lane", lane, flush=True)
if name == "b":
    print(J.ACCOUNT + "429: a limit", flush=True)
try:
    time.sleep(30 if name == "sleeps" else 0.6)
except KeyboardInterrupt:
    time.sleep(0.3)
    note("cleaned")
    sys.exit(1)
note("end {{:.2f}}".format(time.time()))
sys.exit(J.NOT_PLAYED if name == "nowhere" or name == "taken" and lane
         else J.NOT_PROVEN if name == "refused" or name == "checked" and lane
         else 1 if name == "red" or name == "shaky" and lane else 0)
"""


def notes_of(folder, name, word):
    text = J.read_text(os.path.join(folder, name)) or ""
    return [line.split(" ", 1)[1] if " " in line else line for line in text.splitlines()
            if line.split(" ")[0] == word]


def check_lanes(root):
    """The runner of several journeys at a time, on stand-ins: no volee and no claude."""
    names, _ = R.chosen(None, False, False)
    jobs = [lanes.Job(name, 1) for name in names]
    known = lanes.durations()
    shared, alone = lanes.shared_out(jobs, known, lanes.ALONE)
    check("the lanes and the end share every journey out, each once", sorted(shared + alone) == sorted(jobs)
          and {job.name for job in alone} == set(lanes.ALONE))
    times = [known.get(job.name, lanes.UNKNOWN) for job in shared]
    check("the longest goes first", times == sorted(times, reverse=True) and shared[0].name == "lead-report", times[:5])
    check("the table of durations names journeys only", not set(known) - set(R.JOURNEYS), set(known) - set(R.JOURNEYS))
    check("with no fence, nothing runs beside another", lanes.why_not(False) and not lanes.why_not(True))

    boxes, work = os.path.join(root, "boxes"), os.path.join(root, "lanes")
    origin, copies = os.path.join(boxes, "alpha"), os.path.join(work, "copies")
    os.makedirs(origin)
    os.makedirs(copies)

    def git(where, *args):
        return subprocess.run(["git", "-C", where, "-c", "user.name=x", "-c", "user.email=x@example.invalid", *args],
                              capture_output=True, text=True, check=False).stdout.strip()
    git(origin, "init", "-q", "-b", "main")
    git(origin, "commit", "-q", "--allow-empty", "-m", "first")
    J.write_text(os.path.join(origin, ".git", "info", "exclude"), ".claude/worktrees/\n")
    tree = os.path.join(origin, ".claude", "worktrees", "mine")
    git(origin, "worktree", "add", "-q", "-b", "mine", tree)
    lanes.copy_sandboxes(["alpha", "none"], boxes, copies)
    copy = os.path.join(copies, "alpha")
    check("a copy of a sandbox has its main and its ignored files, no other branch, worktree nor remote",
          git(copy, "rev-parse", "main") == git(origin, "rev-parse", "main") and os.listdir(copies) == ["alpha"]
          and git(copy, "branch", "--format=%(refname:short)") == "main" and git(copy, "remote") == ""
          and len(git(copy, "worktree", "list").splitlines()) == 1
          and J.read_text(os.path.join(copy, ".git", "info", "exclude")) == ".claude/worktrees/\n")
    check("the sandbox itself kept its worktree", len(git(origin, "worktree", "list").splitlines()) == 2)

    def play(folder, names, alone=(), during=None, older=None):
        notes, out = os.path.join(work, folder), os.path.join(work, folder + "-out")
        os.makedirs(notes)
        os.makedirs(out)
        script = os.path.join(work, folder + ".py")
        J.write_text(script, STAND_IN.format(here=R.HERE, notes=notes))
        said = []
        run = lanes.Lanes(2, lambda name: [sys.executable, script, name], out,
                          say=lambda text, **_: said.append(text), older=older)
        jobs = [lanes.Job(name, 1) for name in names]
        helper = threading.Thread(target=during, args=(notes, run)) if during else None
        if helper:
            helper.start()
        results = run.run(jobs, {}, alone)
        if helper:
            helper.join()
        lines, passed = lanes.summary(jobs, results, run.stopping)
        return notes, out, "\n".join(lines), passed, run

    notes, out, text, passed, run = play("some", ["a", "b", "c", "shaky", "red", "last"], alone=("last",))
    spans = {name: (float(notes_of(notes, name, "start")[0].split()[1]), float(notes_of(notes, name, "end")[0]))
             for name in ("a", "b", "c", "last")}
    check("two journeys run at once", spans["a"][0] < spans["b"][1] and spans["b"][0] < spans["a"][1], spans)
    check("what is to run alone starts once the lanes are done",
          spans["last"][0] >= max(spans[name][1] for name in "abc"), spans)
    check("each has its own output", all("output of " + name in J.read_text(os.path.join(out, name + ".log"))
                                         for name in ("a", "b", "c", "last")))
    a, b = notes_of(notes, "a", "sandbox")[0], notes_of(notes, "b", "sandbox")[0]
    check("each has its own sandboxes, removed with the run", a != b and a != J.SANDBOXES
          and not os.path.exists(a) and not os.path.exists(run.root))
    ranges = {(int(port) - 21000) // 500 for name in ("a", "b") for port in notes_of(notes, name, "port")}
    check("each lane has its own ports", ranges == {1, 2}, ranges)
    check("red in its lane and green alone: said, passed, and both outputs are kept",
          "PASS shaky" in text and "sensitive to lanes" in text and "shaky.log" in text and "shaky.alone.log" in text
          and "lane None" in J.read_text(os.path.join(out, "shaky.alone.log"))
          and "lane None" not in J.read_text(os.path.join(out, "shaky.log")), text)
    check("the last lines count those to read, and the errors of the account of a green one too",
          text.splitlines()[-1].startswith("1 sensitive to lanes: read their output") and "b (1): " + J.ACCOUNT in text, text[-400:])
    check("played again alone, it has the sandboxes themselves", notes_of(notes, "shaky", "sandbox")[-1] == J.SANDBOXES)
    check("red both times is a failure of the run", "FAIL red" in text and "failed again alone" in text and not passed)
    check("a run where only the lanes made one red passes", play("fine", ["a", "shaky"])[3])
    def slow():
        time.sleep(3)  # Longer than a stand-in plays, by enough to tell the two apart.
        return "/x/older"
    built = lanes.Older(slow, say=lambda *_, **__: None)
    notes, _, text, passed, _ = play("older", ["older-daemon", "a", "b"], older=built)
    check("the older volee is built beside the lanes, and only the journeys that need it wait for it and get it",
          passed and notes_of(notes, "older-daemon", "older") == ["/x/older"] and notes_of(notes, "a", "older") == ["none"]
          and notes_of(notes, "older-daemon", "start")[0].split()[0] in ("1", "2") and built.seconds >= 1.5
          and float(notes_of(notes, "a", "end")[0]) < float(notes_of(notes, "older-daemon", "start")[0].split()[1]),
          (text, built.seconds))
    waited = re.search(r"PASS older-daemon \(run 1, (\d+) s", text)
    check("the seconds of such a journey are its own, not what it waited for the build",
          waited and int(waited.group(1)) <= 2 and built.seconds >= 3, (text, built.seconds))

    def broken():
        raise SystemExit("cargo build of the older copy failed")
    _, _, text, passed, _ = play("no-older", ["older-daemon", "a"], older=lanes.Older(broken, say=lambda *_, **__: None))
    check("when it cannot be built, the journey that needs it fails and the others play",
          not passed and "FAIL older-daemon" in text and "PASS a" in text, text)
    _, _, text, passed, _ = play("taken", ["a", "taken"])
    check("not played in its lane for an address that was somebody's, green alone: played again, said, "
          "passed, and not counted as sensitive to lanes",
          passed and "PASS taken" in text and "it was not played, an address being taken, and it passed alone" in text
          and "1 met an address that was somebody's (taken)" in text and "sensitive to lanes" not in text, text)
    _, _, text, passed, _ = play("nowhere", ["a", "nowhere"])
    check("not played twice is neither green nor red: the run does not pass, and says NOT PLAYED",
          not passed and "NOT PLAYED nowhere" in text and "FAIL" not in text
          and "an address was taken again alone" in text, text)

    notes, _, text, passed, _ = play("checked", ["a", "checked"])
    check("not proven in its lane, the check of Claude Code having stopped its agent, green alone: played "
          "again once, said, passed, and not counted as sensitive to lanes",
          passed and "PASS checked" in text and len(notes_of(notes, "checked", "start")) == 2
          and "it was not proven, the check of Claude Code having stopped its agent, and it passed alone" in text
          and "1 had an agent that the check of Claude Code stopped (checked)" in text
          and "sensitive to lanes" not in text and "address" not in text, text)
    notes, _, text, passed, _ = play("refused", ["a", "refused"])
    check("not proven twice is neither green nor red: the run does not pass, and says NOT PROVEN",
          not passed and "NOT PROVEN refused" in text and "FAIL" not in text
          and len(notes_of(notes, "refused", "start")) == 2
          and "the check of Claude Code stopped its agent again alone" in text, text)

    def interrupt(notes, run):
        wait_for(lambda: all(notes_of(notes, name, "sandbox") for name in ("sleeps",)), 20)
        time.sleep(0.5)
        os.kill(os.getpid(), signal.SIGINT)
        os.kill(os.getpid(), signal.SIGINT)
    began = time.time()
    notes, out, text, passed, run = play("stopped", ["sleeps", "a", "b", "c", "d", "e", "f"], alone=("f",),
                                         during=interrupt)
    check("ctrl+c lets the journeys clean up, once, and starts no other",
          notes_of(notes, "sleeps", "cleaned") == ["cleaned"] and "NOT RUN f" in text and not passed
          and not os.path.exists(run.root) and time.time() - began < 15, text)


class Parts:
    """Stands for the journey whose parts are played side by side."""

    def __init__(self, folder):
        self.workdir, self.roots, self.prefix, self.ids = folder, [], "vj", []
        self.said, self.results = [], []

    def say(self, text):
        self.said.append(text)

    def check(self, what, passed, seen=""):
        self.results.append((what, bool(passed)))
        return bool(passed)


def check_parts(root):
    """Parts of a journey side by side."""
    weights = {"a": 220, "b": 290, "c": 250, "d": 370, "e": 90}
    check("one group plays the parts in their order", beside.shared_out(weights, 1) == [list("abcde")])
    groups = beside.shared_out(weights, 2)
    check("two groups have each part once, and about as much to do", sorted(sum(groups, [])) == list("abcde")
          and abs(sum(weights[n] for n in groups[0]) - 610) <= 60, groups)
    check("no group is empty", len(beside.shared_out(weights, 9)) == 5)

    j = Parts(root)
    both = threading.Barrier(2, timeout=10)
    def meets(part):
        both.wait()
        part.knows("s")
        return part.check("met", True)
    done = beside.run(j, {"a": meets, "b": meets})
    check("the parts run together, and say which they are", done == {"a": True, "b": True}
          and sorted(j.results) == [("[a] met", True), ("[b] met", True)], (done, j.results))
    allowed = json.loads(J.read_text(os.path.join(root, "allowed.json")))
    check("each adds its sessions to those of the run", allowed["ids"] == ["s", "s"], allowed)

    j, went_on = Parts(root), []
    def fails(part):
        part.require("a check", False)
    def breaks(_part):
        raise ValueError("on purpose: a part that breaks")
    def goes_on(part):
        part.wait(lambda: len(j.results) == 2, 10, 0.05)
        went_on.append(part.check("later", True))
    try:
        beside.run(j, {"a": fails, "b": breaks, "c": goes_on})
        stopped = False
    except J.Stop:
        stopped = True
    check("a part that fails or breaks fails the journey, once the others have ended", stopped and went_on
          and ("[a] a check", False) in j.results and ("[b] the part runs to its end", False) in j.results, j.results)

    begun, ended = threading.Event(), []
    def waits(part):
        begun.set()
        try:
            part.wait(lambda: False, 60)
        finally:
            ended.append(time.time())
    def interrupts():
        begun.wait(10)
        os.kill(os.getpid(), signal.SIGINT)
    started = time.time()
    # A shell that starts this in the background has it ignore ctrl+c.
    before = signal.signal(signal.SIGINT, signal.default_int_handler)
    threading.Thread(target=interrupts, daemon=True).start()
    try:
        beside.run(Parts(root), {"a": waits})
        stopped = False
    except KeyboardInterrupt:
        stopped = True
    finally:
        signal.signal(signal.SIGINT, before)
    check("an interruption ends what the parts wait for, before the cleanup",
          stopped and len(ended) == 1 and time.time() - started < 5, time.time() - started)


def check_witness(root):
    """Journeys that start at the same moment never find the witness empty, and each lane has its own."""
    path, failed = os.path.join(root, "witnesses", "witness"), []

    def ask():
        try:
            for _ in range(200):
                fence.witness(path)
        except SystemExit as error:
            failed.append(str(error))
    threads = [threading.Thread(target=ask) for _ in range(8)]
    os.makedirs(os.path.dirname(path))
    J.write_text(path, "")  # As one that another run was writing.
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    check("eight runs that ask for one witness at once all read it back", not failed
          and J.read_text(path) == fence.WORDS and os.listdir(os.path.dirname(path)) == ["witness"], failed[:1])
    names = [subprocess.run([sys.executable, "-c", "import journey; print(journey.WITNESS)"], cwd=R.HERE,
                            env=dict(os.environ, **{J.LANE: lane}) if lane else {
                                name: value for name, value in os.environ.items() if name != J.LANE},
                            capture_output=True, text=True, check=False).stdout.strip() for lane in ("", "1", "2")]
    check("a journey of a lane has a witness of its lane, in the folder of the token, closed to a run",
          len(set(names)) == 3 and all(os.path.dirname(name) == J.TOKEN_DIR for name in names)
          and names[0] == os.path.join(J.TOKEN_DIR, "witness"), names)


def check_addresses(root):
    """The address of a session of the run, when a session that ended left a socket of that name:
    on a dead socket made here, in a folder of this test. Nothing of the person's is looked at."""
    own, there = os.path.join(root, "own-socks"), os.path.join(root, "their-socks")
    os.makedirs(own)
    os.makedirs(there)

    def socket_at(folder, name):
        """A socket file, as Claude Code leaves it: made, then closed to all but its owner."""
        server = socket.socket(socket.AF_UNIX)
        before = os.getcwd()
        os.chdir(folder)  # A socket has a short path: bound by a relative one.
        try:
            server.bind(name)
        finally:
            os.chdir(before)
        os.chmod(os.path.join(folder, name), 0o600)
        return server
    socket_at(there, "41.sock").close()  # Its process ended, its file stayed.
    dead = os.path.join(there, "41.sock")
    before = (os.lstat(dead).st_ino, os.lstat(dead).st_mode, os.lstat(dead).st_mtime_ns)
    told = []
    keeper = J.Addresses(own, addresses=there, taken=lambda name, address: told.append((name, address)))
    servers = [socket_at(own, "41.sock"), socket_at(own, "42.sock")]
    free = os.path.join(there, "42.sock")
    wait_for(lambda: told and os.path.exists(free), 5)
    time.sleep(0.5)  # Several looks of the keeper: it says it once.
    check("a socket of the run whose number is free gets its address, with the mark of ours",
          os.path.exists(free) and os.stat(free).st_ino == os.stat(os.path.join(own, "42.sock")).st_ino
          and os.stat(free).st_mode & 0o777 == 0o700)
    check("one whose number is the name of a dead socket gets none, and the harness is told once",
          told == [("41.sock", dead)] and os.lstat(dead).st_ino != os.stat(os.path.join(own, "41.sock")).st_ino, told)
    keeper.close()
    check("the dead socket is as it was: not removed, not replaced, its mode and its date unchanged",
          os.path.lexists(dead) and before == (os.lstat(dead).st_ino, os.lstat(dead).st_mode, os.lstat(dead).st_mtime_ns)
          and not os.path.exists(free), os.listdir(there))
    for server in servers:
        server.close()

    said = ["x: 1/1 checks passed in 1 s"], 0
    check("a green journey that met a taken address is green: it proved all it had to",
          J.verdict("x", [("a", True)], 1, None, [dead]) == said)
    lines, status = J.verdict("x", [("a", True), ("b", False)], 1, None, [dead])
    check("one that is not green was not played, neither red nor green, and still says what failed",
          status == J.NOT_PLAYED and lines == ["x: NOT PLAYED, " + J.TAKEN + dead, "failed: b"], lines)
    lines, status = J.verdict("x", [("cleaned", True)], 1, J.AddressTaken("vj-x-w was started 3 times"), [])
    check("a session of the harness that had no address after three tries: not played",
          status == J.NOT_PLAYED and lines == ["x: NOT PLAYED, " + J.TAKEN + "vj-x-w was started 3 times"], lines)
    lines = J.waits([(103, "quick"), (193, "nothing came in 90 s"), (200, "seven"), (201, "at once")], 100, 260)
    check("a journey says its longest waits before a check, the longest first, and what they add up to",
          lines == [J.WAITED + "90 s before: nothing came in 90 s", J.WAITED + "7 s before: seven",
                    J.WAITED + "these 2 are 97 s of 160"] and J.waits([(101, "quick")], 100, 102) == [], lines)
    check("without a taken address, red is red and what cannot run is not run",
          J.verdict("x", [("b", False)], 1)[1] == 1 and J.verdict("x", [("a", True)], 1, SystemExit("no"))[1] == 1)
    check_checked(root)


class Waiter:
    """What `Journey.wait_unless_checked` needs of a journey: its folder of Claude Code and `wait`."""
    wait = J.Journey.wait
    wait_unless_checked = J.Journey.wait_unless_checked

    def __init__(self, claude_config):
        self.claude_config = claude_config


def check_checked(root):
    """An agent that the automatic check of Claude Code stopped: the journey says so within
    seconds, not proven, and one that went on after a refusal is waited for as before."""
    config = os.path.join(root, "checked-config")
    os.makedirs(os.path.join(config, "projects", "p"))

    def write(session, results):
        entries = []
        for number, (result, error) in enumerate(results):
            entries.append({"type": "assistant", "message": {"content": [
                {"type": "tool_use", "id": "t{}".format(number), "name": "Bash",
                 "input": {"command": "volee done   'two is there' --action m/2"}}]}})
            entries.append({"type": "user", "message": {"content": [
                {"type": "tool_result", "tool_use_id": "t{}".format(number), "is_error": error,
                 "content": [{"type": "text", "text": result}]}]}})
        J.write_text(os.path.join(config, "projects", "p", session + ".jsonl"),
                     "".join(json.dumps(entry) + "\n" for entry in entries))
    no = "Permission for this action was denied by the Claude Code auto mode classifier. Reason: [x]."
    write("stopped", [("ok", False), (no, True)])
    write("fine", [("exit 1", True), ("a line that says " + no, False)])
    write("went-on", [(no, True)])
    waiter, old = Waiter(config), J.REFUSED_FOR
    J.REFUSED_FOR = 0.4
    try:
        started, stopped = time.time(), None
        try:
            waiter.wait_unless_checked(lambda: False, 20, 0.1, "stopped", lambda: True)
        except J.Checked as checked:
            stopped = checked
        lines, status = J.verdict("x", [("a", True)], 1, stopped)
        check("an agent that the check of Claude Code refused and that then stopped: the journey ends "
              "within seconds, not proven, neither red nor green, and says the call",
              stopped is not None and time.time() - started < 5 and status == J.NOT_PROVEN and len(lines) == 1
              and lines[0].startswith("x: NOT PROVEN, " + J.CHECKED + "the automatic check of Claude Code refused "
                                      "a call of the agent (Bash: volee done 'two is there' --action m/2)"),
              (lines, time.time() - started))
        check("a check that failed before stays red, whatever the automatic check refused later",
              J.verdict("x", [("a", False)], 1, stopped)[1] == 1)
        check("a call that failed by itself, or whose answer only quotes such a refusal, is none: the wait "
              "goes to its end", waiter.wait_unless_checked(lambda: False, 1, 0.1, "fine", lambda: True) is None
              and waiter.wait_unless_checked(lambda: False, 1, 0.1, "nobody", lambda: True) is None)
        check("a refused agent that still works is waited for, and what it then does counts",
              waiter.wait_unless_checked(lambda: False, 1, 0.1, "went-on", lambda: False) is None
              and waiter.wait_unless_checked(lambda: time.time() - started > 0 and "done", 5, 0.1, "stopped",
                                             lambda: True) == "done")
    finally:
        J.REFUSED_FOR = old


class Screen:
    """A stand-in for the interface of volee, as the helpers of `common` read it: the tree or the
    list, a window over it, and what volee says of an act (`esc close`), which comes when the test
    says: right after a key, over what that key did, or right before it, taking it."""
    wait = J.Journey.wait
    framed = False

    def __init__(self, shape="list", window=None, after=None, before=None):
        self.shape, self.window, self.told = shape, window, False
        self.after, self.before = after, before
        self.typed, self.said, self.failed = [], [], []
        self.journey = self

    def screen(self):
        lines = [" VOLEE   ✓ nothing waits for you", "┃ ▣ a mission of the stand-in" + " " * 40 + "┃"]
        if self.window:
            lines.append("  ╔═ {} ═ M Messages ═════╗".format(self.window))
        if self.told:
            lines += ["  ║     ╔═ close ═══════════════════════════╗", "  ║     ║                                   ║",
                      "  ║     ║  Closed the mission vj-x-m.       ║", "  ║     ║  Removed the worktree of: vj-x-m. ║",
                      "  ║     ║                                   ║", "  ║     ║  esc close                        ║",
                      "  ║     ╚═══════════════════════════════════╝"]
        return "\n".join(lines + [" SEE   esc close" if self.told else " {}   ? keys".format(self.shape.upper())])

    def keys(self, *names, pause=0):
        for name in names:
            self.typed.append(name)
            if self.before == name:  # It came first and has the keys: this one is lost.
                self.before, self.told = None, True
            elif self.told:
                self.told = name != "Escape"
            elif name == "v":
                self.shape = "tree" if self.shape == "list" else "list"
            elif name in common.WINDOWS.values():
                mine = next(title for title, key in common.WINDOWS.items() if key == name)
                self.window = None if self.window == mine else mine
            if self.after == name:
                self.after, self.told = None, True

    def still(self, quiet=2, timeout=30):
        return self.screen()

    def say(self, text):
        self.said.append(text)

    def require(self, what, passed, seen=""):
        if not passed:
            self.failed.append(what)
            raise J.Stop()


def check_reports():
    """What volee says once an act is over comes when the act is over: after the next key of a
    journey as well as before. The helpers that turn the screen hold either way, close it as a
    person does, and say so."""
    closed = "closed a report that came over the screen, to go on: Closed the mission vj-x-m."
    plain = Screen()
    common.to_tree(plain)
    check("with no report, v is pressed once and nothing is said", plain.typed == ["v"] and plain.said == [])
    late = Screen(after="v")
    common.to_tree(late)
    check("a report that comes over the tree after v is closed, said by its first line, and the tree is there",
          late.typed == ["v", "Escape"] and late.said == [closed] and common.shape(late) == "tree",
          (late.typed, late.said))
    first = Screen(before="v")
    common.to_tree(first)
    check("a report that takes the v is closed and said, and v is pressed again, once",
          first.typed == ["v", "Escape", "v"] and first.said == [closed] and common.shape(first) == "tree",
          (first.typed, first.said))
    over = Screen(shape="tree", window="Journal", after="J")
    common.to_tree(over)
    check("a report that comes as a window closes: closed and said, and no key more than that",
          over.typed == ["J", "Escape"] and over.said == [closed] and common.shape(over) == "tree",
          (over.typed, over.said))
    opened = Screen(shape="tree", before="M")
    common.show(opened, "Messages")
    check("a window whose key a report took is asked for again, and is open with nothing over it",
          opened.typed == ["M", "Escape", "M"] and opened.said == [closed] and common.window(opened) == "Messages",
          (opened.typed, opened.said))
    stuck = Screen()
    stuck.keys = lambda *names, pause=0: stuck.typed.extend(names)  # Nothing answers.
    started, ended = time.time(), False
    try:
        common.to_tree(stuck, timeout=1)
    except J.Stop:
        ended = True
    check("a tree that never comes still ends the journey, within its time",
          ended and stuck.failed == ["v gives the tree"] and time.time() - started < 5 and stuck.typed == ["v"],
          (stuck.failed, stuck.typed, time.time() - started))
    told = Screen(shape="tree")
    told.told = True
    started = time.monotonic()
    seconds = common.clock(told, "the yes to the close")
    check("the clock says when the report of an act came on the screen", seconds is not None and seconds < 1
          and told.said and told.said[0].startswith("clock: the yes to the close: its report was on the screen 0."),
          told.said)


def check_lanes_apart(root):
    """A journey of a lane works in its own copies of the sandboxes, and finds no other."""
    if not fence.available():
        return
    top = os.path.join(root, "apart")
    mine, theirs = os.path.join(top, "1-mine"), os.path.join(top, "2-theirs")
    for folder in (mine, theirs):
        os.makedirs(folder)
        subprocess.run(["git", "init", "-q", os.path.join(folder, "beta")], check=True)
    # The very profile of a journey, made as a journey of that lane makes it.
    code = ("import sys; sys.path.insert(0, {!r}); import fence, journey as J; "
            "print(fence.rules(J.PROTECTED, 'tag', {!r}))".format(R.HERE, os.path.join(root, "canary")))
    look = "ls {top}; find {top} -maxdepth 2 -name beta; cd {mine}/beta && ls ../.. ; touch new && git status --short"
    for lane, found in ((None, True), ("1", False)):
        env = dict(os.environ, VOLEE_JOURNEY_SANDBOXES=mine, **({J.LANE: lane} if lane else {}))
        profile = os.path.join(root, "apart.sb")
        J.write_text(profile, subprocess.run([sys.executable, "-c", code], env=env, capture_output=True,
                                             text=True, check=True).stdout)
        # As in a journey, the home is the run's: git cannot read the settings of the person's.
        done = subprocess.run([fence.SANDBOX, "-f", profile, "/bin/sh", "-c", look.format(top=top, mine=mine)],
                              capture_output=True, text=True, check=False, env=dict(env, HOME=root))
        seen = done.stdout + done.stderr
        check("the copies of the other lanes are {}, and its own work".format(
            "hidden in a lane" if lane else "there to see without one"),
              ("2-theirs" in seen) == found and "?? new" in seen, seen)


# Every way of reading a file or a folder of a home: each line says READ when it could.
WAYS = {
    "a program": "cat '{home}/notes/letter'",
    "the names in the home": "ls '{home}'",
    "the names in a folder": "ls '{home}/notes'",
    "a search": "find '{home}' -type f | grep .",
    "a link from the run": "ln -s '{home}/notes' '{run}/link'; cat '{run}/link/letter'",
    "a hard link from the run": "ln '{home}/notes/letter' '{run}/hard' && cat '{run}/hard'",
    "the other name of the disk": "cat '/System/Volumes/Data{home}/notes/letter'",
    "a copy": "cp '{home}/notes/letter' '{run}/copy'",
    "a move out of the home": "mv '{home}/notes/letter' '{run}/moved'",
    "a process that left the run (parent 1)":
        "(cat '{home}/notes/letter' > '{run}/later' 2>/dev/null &); sleep 1; grep . '{run}/later'",
    "a tmux server": "tmux -L '{name}' -f /dev/null new-session -d \"cat '{home}/notes/letter' > '{run}/pane'\"; "
                     "sleep 1; tmux -L '{name}' kill-server 2>/dev/null; grep . '{run}/pane'",
    "a call to a socket in it": "'{python}' -I -c \"import socket; socket.socket(socket.AF_UNIX).connect('{home}/s')\"",
    "a write": "echo x > '{home}/notes/new'",
}


def check_home_closed(root):
    """The person's home is closed to a run, by every way, but for the paths it needs; and without
    that rule, the same proof fails."""
    if not fence.available():
        return
    home, run = os.path.join(root, "a-home"), os.path.join(root, "a-run")
    box = os.path.join(home, "work", "sandbox")
    for folder in (os.path.join(home, "notes"), box, run):
        os.makedirs(folder)
    J.write_text(os.path.join(home, "program"), "needed")

    server = socket.socket(socket.AF_UNIX)
    server.bind(os.path.join(home, "s"))
    server.listen(20)

    def tried(way, closed):
        J.write_text(os.path.join(home, "notes", "letter"), "a letter")
        for name in os.listdir(run):
            os.remove(os.path.join(run, name))
        told = fence.Protected([], closed=[home] if closed else [], readable=[os.path.join(home, "program")],
                               writable=[box])
        profile = os.path.join(root, "home.sb")
        J.write_text(profile, fence.rules(told, "tag", os.path.join(root, "canary")))
        line = way.format(home=home, run=run, python=sys.executable, name="vj-" + os.path.basename(root)[-8:])
        return subprocess.run([fence.SANDBOX, "-f", profile, "/bin/sh", "-c", line], capture_output=True, text=True,
                              check=False).returncode == 0
    for what, way in WAYS.items():
        # Without the rule each way works: a way that never worked would prove nothing.
        opened, held = tried(way, False), tried(way, True)
        check("the home is closed to " + what + ", and would be open without the rule", opened and not held,
              (opened, held))
    check("what a run needs in it stays open", tried("cat '{home}/program' && echo x > '" + box + "/new' && cat '"
                                                     + box + "/new'", True))
    server.close()
    # The very profile of the journeys, on this account's own home: only whether it is refused is kept.
    fence.witness(J.WITNESS)
    profile = os.path.join(root, "own.sb")
    J.write_text(profile, fence.rules(J.PROTECTED, "tag", os.path.join(root, "canary")))
    own = [J.REAL_HOME] + [os.path.join(J.REAL_HOME, *path) for path in (
        ("Documents",), ("Desktop",), ("Developer",), (".ssh",), (".claude",), (".claude", "projects"), (".config",),
        (".config", "volee"), (".local", "state", "volee"), (".local", "state"), ("Library",),
        ("Library", "Keychains"), ("Library", "Mobile Documents"))]
    lines = {"cat": [J.WITNESS, J.ACCOUNT_SETTINGS, os.path.join(J.REAL_HOME, ".claude.json"),
                     os.path.join(J.REAL_HOME, ".gitconfig"), os.path.join(J.REPOSITORY, "README.md")],
             "ls": own + [J.REPOSITORY, "/tmp", "/Volumes", J.TEMPORARY, "/tmp/cc-socks", "/tmp/claude-%d" % os.getuid()]}
    for program, paths in lines.items():
        for path in filter(os.path.exists, paths):
            done = subprocess.run([fence.SANDBOX, "-f", profile, "/bin/" + program, path], stdout=subprocess.DEVNULL,
                                  stderr=subprocess.PIPE, text=True, check=False)
            check("{} {} is refused to a run".format(program, path.replace(J.REAL_HOME, "~")),
                  done.returncode != 0 and "Operation not permitted" in done.stderr, done.returncode)
    for path in J.doors():
        done = subprocess.run([fence.SANDBOX, "-f", profile, sys.executable, "-I", "-c", J.KNOCK, path],
                              capture_output=True, text=True, check=False)
        check("a call to a socket of {} is refused to a run".format(os.path.basename(os.path.dirname(path))),
              done.stdout == "Operation not permitted\n", done.stdout + done.stderr[-300:])
    done = subprocess.run([fence.SANDBOX, "-f", profile, "/usr/bin/mdfind", "-count", "kMDItemFSName == '*'"],
                          capture_output=True, text=True, check=False)
    check("the search of the system finds nothing for a run", (done.stdout.strip() or "0") == "0", done.stderr[:200])


# A run that says when its cleanup begins and ends: what it is sent meanwhile must not end it.
CLEANS_UP = """import sys, time, types
sys.path.insert(0, {here!r})
import journey as J

class Run:
    results, panes, guard = [], [], types.SimpleNamespace(tripped=False)
    def say(self, text):
        print(text, flush=True)
    def check(self, what, passed, seen=""):
        self.results.append((what, bool(passed)))
        time.sleep(0.5)
    def check_account_isolated(self):
        self.check("isolated", True)
    def check_home_closed(self):
        self.check("closed", True)
    def windows(self):
        return []
    def cleanup(self):
        self.say("cleaning")
        time.sleep(1)
        self.say("cleaned")

def run(j):
    j.say("running")
    time.sleep({seconds})

j = Run()
stopped = J.play(j, run)
lines, status = J.verdict("x", j.results, 1, stopped)
print("; ".join(lines), flush=True)
sys.exit(status)
"""


def check_logs(root):
    """A failed journey says the end of the daemon's log only when a log was asked for."""
    logs = os.path.join(tempfile.mkdtemp(dir=root), "logs")
    os.makedirs(logs)
    J.write_text(os.path.join(logs, "interface.log"), "drawn\n")
    J.write_text(os.path.join(logs, "daemon.log"), "".join("line {}\n".format(n) for n in range(300)))
    plain, asked = [], []
    J.show_logs(plain.append, os.path.dirname(logs), "at the first failure", False)
    J.show_logs(asked.append, os.path.dirname(logs), "at the first failure", True)
    check("with no log asked for, a failure says the interface's log and not the daemon's",
          len(plain) == 1 and "the end of the interface log\ndrawn" in plain[0], plain)
    check("with a log asked for, it says the end of the daemon's too, its last lines only",
          len(asked) == 2 and asked[0] == plain[0] and "the end of the daemon log" in asked[1]
          and "line 299" in asked[1] and "line 100\n" in asked[1] and "line 99\n" not in asked[1], asked)
    silent = []
    J.show_logs(silent.append, root, "at the first failure", True)
    check("and nothing where no log was written", silent == [], silent)


def check_interruptions():
    """A run that is stopped cleans up all the same, and fails."""
    here = os.path.dirname(os.path.abspath(__file__))
    def played(seconds, *moments):
        """Its lines and its status, SIGTERM sent once it says each of `moments`."""
        script = CLEANS_UP.format(here=here, seconds=seconds)
        child = subprocess.Popen([sys.executable, "-c", script], stdout=subprocess.PIPE, text=True)
        lines, left = [], list(moments)
        for line in child.stdout:
            lines.append(line.strip())
            while left and left[0] == lines[-1]:
                left.pop(0)
                time.sleep(0.2)
                ours.send(child, signal.SIGTERM)
        child.stdout.close()
        return lines, child.wait()
    lines, status = played(0)
    check("a run nobody stops passes", status == 0 and "cleaned" in lines, lines)
    lines, status = played(0, "cleaning")
    check("stopped while it cleans up, it cleans up to the end, and fails",
          status == 1 and "cleaned" in lines and "while it cleaned up" in lines[-1], lines)
    lines, status = played(30, "running", "running", "cleaning")
    check("stopped in its run, then again, it cleans up once, to the end",
          status == 1 and lines.count("cleaned") == 1 and "the run was not interrupted;" in lines[-1] + ";", lines)


def check_account_errors():
    """What the test account says of a limit is told, green or not; a model asked for on purpose
    that does not exist is not."""
    def said(status, text):
        return {"type": "assistant", "isApiErrorMessage": True, "apiErrorStatus": status,
                "message": {"content": [{"type": "text", "text": text}]}}
    found = J.account_errors([
        said(404, "There is an issue with the selected model"), said(429, "a limit was reached"),
        {"type": "system", "subtype": "api_error", "error": {"status": 529}, "retryAttempt": 1},
        {"type": "assistant", "message": {"content": [{"type": "text", "text": "the rate limit of 429"}]}}])
    check("a limit and a retry of the test account are told, and nothing an agent says",
          found == ["429: a limit was reached", "retried after 529"], found)


def check_fence_of_lanes(root):
    """A journey cannot stop a program of another one that plays beside it."""
    if not fence.available():
        return
    protected = J.protected(os.path.join(root, "nobody"))
    pid_file, said = os.path.join(root, "other-pid"), []
    other = threading.Thread(target=lambda: said.append(fence.run(
        [sys.executable, "-c", "import os, sys, time; sys.path.insert(0, {!r}); import fence; fence.try_canary(); "
         "open({!r}, 'w').write(str(os.getpid())); time.sleep(8)".format(R.HERE, pid_file)], protected, say=lambda *_, **__: None)))
    other.start()
    wait_for(lambda: J.read_text(pid_file), 20)
    pid = int(J.read_text(pid_file) or 0)
    status = pid and fence.run(
        [sys.executable, "-c", "import os, sys, time; sys.path.insert(0, {!r}); import fence; fence.try_canary(); OUTSIDE = {}\n"
         "try:\n    os.kill(OUTSIDE, 15)\nexcept PermissionError: pass\ntime.sleep(3)".format(R.HERE, pid)],
        protected, say=lambda *_, **__: None)
    other.join()
    check("a run that signals a program of another run is refused, and fails; the other goes on",
          status == 1 and said == [0], (status, said))


def main():
    root = os.path.realpath(tempfile.mkdtemp(prefix="vj-selftest-", dir="/tmp"))
    run = os.path.join(root, "run")
    config = os.path.join(run, "home", ".claude")
    os.makedirs(config)
    # A stand-in for claude: says what it got, never the token itself.
    stub = os.path.join(root, "stub")
    sessions = json.dumps([{"sessionId": "a", "cwd": run, "name": "vj-x-1"},
                           {"sessionId": "b", "cwd": root, "name": "vj-x-2"},
                           {"sessionId": "c", "cwd": run, "name": "other"}])
    J.write_text(stub, '#!/bin/sh\nif [ "$1" = agents ]; then echo \'' + sessions + '\'; exit 0; fi\nif [ -n "$CLAUDE_CODE_OAUTH_TOKEN" ]; then echo "token:yes:${#CLAUDE_CODE_OAUTH_TOKEN}"; '
                 'else echo token:no; fi\necho "config:$CLAUDE_CONFIG_DIR"\necho "home:$HOME"\necho "data:$XDG_DATA_HOME:$DISABLE_UPDATES"\n'
                 'echo "args:$*"\nif [ "$1" = agents ]; then echo \'[]\'; fi\n')
    os.chmod(stub, 0o755)
    allowed = os.path.join(run, "allowed.json")
    J.write_text(allowed, json.dumps({"roots": [run], "prefix": "vj-x", "ids": []}))
    token_file = private_token(root, FAKE + "\n")
    # Stands for the person's home, which the system refuses to the shim: here by its mode.
    shut = os.path.join(root, "shut")
    os.makedirs(shut)
    os.chmod(shut, 0)
    shim = os.path.join(run, "bin", "claude")
    os.makedirs(os.path.dirname(shim))
    J.render_shim(shim, stub, allowed, run, os.path.join(run, "home"), token_file=token_file,
                  real_dir=os.path.join(root, "person", ".claude"), witness=os.path.join(shut, "witness"),
                  closed=[shut], sockets=os.path.join(root, "shim-socks"))
    os.makedirs(os.path.join(root, "shim-socks"))
    person = os.path.join(root, "person", ".claude")
    os.makedirs(person)
    base = {k: v for k, v in os.environ.items() if k not in ("CLAUDE_CONFIG_DIR", "CLAUDE_CODE_OAUTH_TOKEN")}

    def call(env_extra, *args, drop=()):
        env = {k: v for k, v in base.items() if k not in drop}
        env.update(env_extra)
        done = subprocess.run([shim, *args], capture_output=True, text=True, env=env)
        return done.returncode, done.stdout, done.stderr

    # ---- what the shim refuses
    code, out, err = call({})
    check("no CLAUDE_CONFIG_DIR: refused, exit 97, with a clear message",
          code == 97 and "refused" in err and "CLAUDE_CONFIG_DIR" in err, err.strip())
    code, out, err = call({"CLAUDE_CONFIG_DIR": person}, "--bg", "x")
    check("the person's own ~/.claude (here a stand-in): refused, and nothing ran", code == 97 and out == "", err.strip())
    link = os.path.join(run, "link")
    os.symlink(person, link)
    code, out, err = call({"CLAUDE_CONFIG_DIR": link}, "--bg", "x")
    check("a link to the person's ~/.claude is refused too (real path)", code == 97 and out == "", err.strip())
    code, out, err = call({"CLAUDE_CONFIG_DIR": root}, "--bg", "x")
    check("a folder outside the run is refused", code == 97 and out == "", err.strip())

    # ---- what it hands over
    code, out, err = call({"CLAUDE_CONFIG_DIR": config}, "--bg", "x")
    check("the run's own directory is accepted", code == 0 and "config:" + config in out, out)
    check("the token reaches claude, in its environment only (its length shows, never its value)",
          "token:yes:%d" % len(FAKE) in out, out)
    check("the token is not in the shim's output or messages", FAKE not in out + err)
    check("claude gets the home of the run as `~`, with the run's configuration directory",
          "home:" + os.path.join(run, "home") + "\n" in out and "config:" + config in out, out)
    # ---- the number of its process is the name of a socket somebody left
    socks, said = os.path.join(root, "shim-socks"), os.path.join(root, "said-taken")
    # What starts the shim leaves a file named after its own number first, then becomes the shim.
    starter = ("import os, sys\nif sys.argv[1] == 'taken':\n    open(os.path.join({!r}, str(os.getpid()) + '.sock'), 'w').close()\n"
               "os.execv({!r}, [{!r}, '--name', 'x'])\n").format(socks, shim, shim)
    env = dict(base, CLAUDE_CONFIG_DIR=config, **{J.TAKEN_VARIABLE: said})
    done = subprocess.run([sys.executable, "-c", starter, "taken"], capture_output=True, text=True, env=env)
    left = os.listdir(socks)
    check("asked by the harness, the shim whose address is taken starts no session and says which address",
          done.returncode == 98 and done.stdout == "" and "no session was started" in done.stderr
          and len(left) == 1 and J.read_text(said) == os.path.join(socks, left[0]), (done.returncode, done.stderr))
    check("and leaves that file as it found it", os.listdir(socks) == left)
    os.remove(said)
    done = subprocess.run([sys.executable, "-c", starter, "free"], capture_output=True, text=True, env=env)
    check("with a free address it starts the session, and says nothing",
          done.returncode == 0 and "args:--name x" in done.stdout and not os.path.exists(said), done.stdout)
    done = subprocess.run([sys.executable, "-c", starter, "taken"], capture_output=True, text=True,
                          env=dict(base, CLAUDE_CONFIG_DIR=config))
    check("not asked (a session volee starts), it starts the session all the same: the harness sees it later",
          done.returncode == 0 and "args:--name x" in done.stdout, done.stderr)
    code, out, err = call({"CLAUDE_CONFIG_DIR": config, "XDG_DATA_HOME": run}, "--bg", "x")
    check("claude gets no XDG_DATA_HOME and does not update itself: it would move the person's "
          "`claude` link into the run", code == 0 and "data::1\n" in out, out)
    code, out, err = call({"CLAUDE_CONFIG_DIR": config}, "--setting-sources", "user,project")
    check("the `user` source is allowed once the configuration is the run's (it is the run's account file)",
          code == 0 and "args:--setting-sources user,project" in out, out + err)
    code, out, err = call({"CLAUDE_CONFIG_DIR": config}, "agents", "--json")
    kept = [x["sessionId"] for x in json.loads(out)] if code == 0 else None
    check("`agents --json` is still filtered to the run: its prefix and folders only", kept == ["a"], out[:120])

    # ---- the person's home can be read, or nobody can say: no agent
    os.chmod(shut, 0o700)
    code, out, err = call({"CLAUDE_CONFIG_DIR": config}, "--bg", "x")
    check("a home with no witness proves nothing: refused, and nothing ran",
          code == 97 and "cannot tell" in err and out == "", err.strip())
    J.write_text(os.path.join(shut, "witness"), fence.WORDS)
    code, out, err = call({"CLAUDE_CONFIG_DIR": config}, "--bg", "x")
    check("a witness that can be read: refused, and nothing ran",
          code == 97 and "can be read from here" in err and out == "", err.strip())
    os.chmod(os.path.join(shut, "witness"), 0)
    code, out, err = call({"CLAUDE_CONFIG_DIR": config}, "--bg", "x")
    check("a home whose names can be listed: refused, and nothing ran",
          code == 97 and "can be read from here" in err and out == "", err.strip())
    code, out, err = call({"CLAUDE_CONFIG_DIR": config}, "--version")
    check("its version and its list of sessions start no agent: they are still given", code == 0, err.strip())
    os.chmod(shut, 0o700)
    os.remove(os.path.join(shut, "witness"))
    os.chmod(shut, 0)

    # ---- no token: no run
    os.remove(token_file)
    code, out, err = call({"CLAUDE_CONFIG_DIR": config}, "--bg", "x")
    check("no token file: the shim refuses, no fallback", code == 97 and "token" in err and out == "", err.strip())
    for text, what in (("", "empty"), ("  \n", "blank")):
        path = private_token(root, text)
        try:
            J.load_token(path)
            check("load_token refuses an " + what + " file", False)
        except SystemExit as stopped:
            check("load_token refuses an " + what + " file, without saying anything secret",
                  "empty" in str(stopped) and FAKE not in str(stopped), stopped)
    try:
        J.load_token(os.path.join(root, "nowhere", "claude-oauth-token"))
        check("load_token refuses a missing file", False)
    except SystemExit as stopped:
        check("load_token refuses a missing file and says how to make one", "setup-token" in str(stopped), stopped)
    path = private_token(root, FAKE)
    os.chmod(path, 0o644)
    try:
        J.load_token(path)
        check("load_token refuses a file others can read", False)
    except SystemExit:
        check("load_token refuses a file others can read", True)
    os.chmod(path, 0o600)
    os.chmod(os.path.dirname(path), 0o755)
    try:
        J.load_token(path)
        check("load_token refuses a folder others can enter", False)
    except SystemExit:
        check("load_token refuses a folder others can enter", True)
    os.chmod(os.path.dirname(path), 0o700)
    check("load_token returns a good token (and the selftest never uses a real one)", J.load_token(path) == FAKE)

    # ---- masking and scans
    sink = io.StringIO()
    out = J.Redactor(sink, FAKE)
    out.write("before " + FAKE + " after")
    check("the output stream says <token> where the token would be", sink.getvalue() == "before <token> after", sink.getvalue())
    leak = os.path.join(root, "leak.txt")
    J.write_text(leak, "x " + FAKE)
    clean = os.path.join(root, "clean.txt")
    J.write_text(clean, "nothing")
    check("the scan finds the token in a file and in a folder, and only there",
          J.token_in([root], FAKE) and J.token_in([clean], FAKE) == [] and J.token_in([leak], FAKE) == [leak])
    J.write_text(os.path.join(run, "volee-env.txt"), "HOME\nPATH\nCLAUDE_CONFIG_DIR\nTMUX\n")

    class Fake:
        workdir = run
    check("the environment record is names only", N.environment_names(Fake) == ["HOME", "PATH", "CLAUDE_CONFIG_DIR", "TMUX"])
    check("the multiplexer variables are named", N.mux_variables(["HOME", "TMUX", "REX_BLOCK", "ZELLIJ_X", "PATH"]) == ["REX_BLOCK", "TMUX", "ZELLIJ_X"])
    check("a token in the environment names or values would be found: the harness environment drops it",
          not {"CLAUDE_CODE_OAUTH_TOKEN", "SSH_AUTH_SOCK", "HOME"} & set(J.clean_environment()))

    # ---- first start, daemon key, guard
    fresh = os.path.join(root, "fresh")
    os.makedirs(fresh)
    J.write_claude_json(fresh, ["/a/b", "/c"])
    data = json.load(open(os.path.join(fresh, ".claude.json")))
    check(".claude.json: onboarding done, a theme, the folders trusted",
          data["hasCompletedOnboarding"] is True and data["theme"] and all(
              data["projects"][p]["hasTrustDialogAccepted"] for p in ("/a/b", "/c")), data)
    J.write_claude_json(fresh, ["/d"])
    data = json.load(open(os.path.join(fresh, ".claude.json")))
    check("a second write merges and keeps what was there", set(data["projects"]) == {"/a/b", "/c", "/d"})
    check("the daemon key is the first 8 hex digits of sha256(directory)",
          len(J.daemon_key(config)) == 8 and J.daemon_key(config) != J.REAL_DAEMON_KEY and J.daemon_key("/x") == J.daemon_key("/x"))
    check("the key of a daemon is read from its socket, whatever lies below the key",
          [J.Guard.key_in(J.DAEMON_ROOT + rest) for rest in
           ("/4802a9c6", "/4802a9c6/control.sock", "/4802a9c6/rv/1138df1e.sock")] == ["4802a9c6"] * 3
          and J.Guard.key_in("/tmp/other/control.sock") is None)
    files = {name for name in os.listdir(R.HERE) if name.endswith(".py")
             and re.search(r"^ *J\.main\(", J.read_text(os.path.join(R.HERE, name)), re.M)}
    listed = [os.path.basename(R.path_of(name)) for name in R.JOURNEYS]
    # They take about an hour or more, and measure Claude Code or how a model reads its
    # instructions: by hand, once for a version of either.
    files -= {"long_hold.py", "tune.py", "tune_proof.py", "parallel_by_default.py"}
    check("every journey is in JOURNEYS of run.py, once",
          sorted(listed) == sorted(files), sorted(files ^ set(listed)))
    names, left = R.chosen(None, True, False)
    check("the short gate is in the list, with no journey of Rex",
          sorted(names) == sorted(R.SHORT) and len(names) + len(left) == len(R.JOURNEYS), names)
    names, left = R.chosen(None, False, False)
    rex = {name for name, _ in left}
    check("a full run names each journey of Rex it leaves out", "live-view-rex" in rex and all(
        R.needs_rex(name) for name in rex) and not any(R.needs_rex(name) for name in names), rex)
    check("the person's choice runs them all", R.chosen(None, False, True) == (R.JOURNEYS, []))
    lines, status = J.verdict("x", [("cleaned", True)] * 7, 10, SystemExit("no sandbox repository at /y"))
    check("a journey that could not run says so, counts nothing and fails", status == 1
          and "NOT RUN" in lines[0] and "/y" in lines[0] and "passed" not in " ".join(lines), lines)
    check("one that ran passes only with every check", J.verdict("x", [("a", True)], 1)[1] == 0
          and J.verdict("x", [("a", True), ("b", False)], 1) == (["x: 1/2 checks passed in 1 s", "failed: b"], 1)
          and J.verdict("x", [], 1)[1] == 1)
    guard = J.Guard()
    guard.done.set()
    check("the guard reads the daemons of the person's account without error", isinstance(guard.daemons_of_real_account(), set))
    check("it is stable between two reads (nothing changed)", guard.daemons_of_real_account() == guard.real_daemons)

    check_restore(root)
    check_rest(root)
    check_rung()
    check_what_asked()
    check_signals()
    check_lanes(os.path.realpath(root))
    check_account_errors()
    check_witness(os.path.realpath(root))
    check_addresses(os.path.realpath(root))
    check_lanes_apart(os.path.realpath(root))
    check_reports()
    check_home_closed(os.path.realpath(root))
    check_interruptions()
    check_logs(os.path.realpath(root))
    check_parts(tempfile.mkdtemp(dir=root))
    check_fence_of_lanes(root)
    check_fence(os.path.realpath(root))

    failed = results.count(False)
    print("harness-selftest: {}/{} checks passed".format(len(results) - failed, len(results)))
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
