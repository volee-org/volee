"""What `perf.py` measures with: a volee of its own among agents that do not exist.

`Bench` is one daemon in a home, a state directory, a socket and a hook port of its own, with the
agents of `fakeclaude.py` in real git worktrees. No model is called and no account is read.
"""
import collections
import concurrent.futures
import ctypes
import http.client
import json
import os
import re
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import uuid

import fakeclaude
import journey as J
import ours

COLS, ROWS = 280, 84

# ---- what a process used ------------------------------------------------------------------------

class _Usage(ctypes.Structure):
    """`struct rusage_info_v4` of macOS, <sys/resource.h>."""
    _fields_ = [("uuid", ctypes.c_uint8 * 16)] + [(name, ctypes.c_uint64) for name in (
        "user system idle_wakeups interrupt_wakeups pageins wired resident footprint started exited "
        "child_user child_system child_idle child_interrupt child_pageins child_elapsed "
        "disk_read disk_written qos_default qos_maintenance qos_background qos_utility qos_legacy "
        "qos_initiated qos_interactive billed serviced logical_writes footprint_max instructions "
        "cycles billed_energy serviced_energy footprint_interval runnable").split()]


class _Timebase(ctypes.Structure):
    _fields_ = [("up", ctypes.c_uint32), ("down", ctypes.c_uint32)]


if sys.platform == "darwin":
    _LIBC = ctypes.CDLL(None, use_errno=True)
    _BASE = _Timebase()
    _LIBC.mach_timebase_info(ctypes.byref(_BASE))


def usage(pid):
    """What a process used since it started: seconds of processor, its own and those of the
    programs it started and that ended, millions of instructions (None where the system does not
    say), megabytes it holds now and the most it held."""
    if sys.platform == "darwin":
        told = _Usage()
        if _LIBC.proc_pid_rusage(int(pid), 4, ctypes.byref(told)) != 0:
            raise RuntimeError("process {} is gone".format(pid))
        seconds = _BASE.up / _BASE.down / 1e9
        return {"cpu": (told.user + told.system) * seconds,
                "children": (told.child_user + told.child_system) * seconds,
                "instructions": told.instructions / 1e6,
                "memory": told.footprint / 1e6, "peak": told.footprint_max / 1e6}
    with open("/proc/{}/stat".format(pid)) as file:
        fields = file.read().rpartition(")")[2].split()
    tick = os.sysconf("SC_CLK_TCK")
    with open("/proc/{}/statm".format(pid)) as file:
        pages = int(file.read().split()[1])
    return {"cpu": (int(fields[11]) + int(fields[12])) / tick,
            "children": (int(fields[13]) + int(fields[14])) / tick,
            "instructions": None, "memory": pages * os.sysconf("SC_PAGE_SIZE") / 1e6,
            "peak": None}


def heaviest(most=10):
    """The `most` programs that use the processor most right now, one line each: percent of one
    core, pid and command, cut short. It is what the system says of the last seconds and no
    measure: it names who to look at when a window was not quiet. The lines name programs of this
    machine: they go to the output of a run, never to a file that git keeps."""
    order = ["-r"] if sys.platform == "darwin" else ["--sort=-pcpu"]
    try:
        told = subprocess.run(["ps", "-axo", "pcpu=,pid=,command="] + order, capture_output=True,
                              text=True, timeout=10).stdout
    except (OSError, subprocess.SubprocessError):
        return []
    return [" ".join(line.split())[:110] for line in told.splitlines()[:most]]


def machine_seconds():
    """Seconds of processor the whole machine used since it started, all cores together."""
    if sys.platform == "darwin":
        ticks, count = (ctypes.c_uint32 * 4)(), ctypes.c_uint32(4)
        # Asked each time: a port of the kernel does not outlive a fork (`as_the_person`).
        if _LIBC.host_statistics(_LIBC.mach_host_self(), 3, ticks, ctypes.byref(count)) != 0:
            raise RuntimeError("macOS does not say what the machine uses")
        user, system, _idle, nice = ticks
        return (user + system + nice) / 100.0
    with open("/proc/stat") as file:
        numbers = [int(word) for word in file.readline().split()[1:9]]
    return (sum(numbers) - numbers[3] - numbers[4]) / os.sysconf("SC_CLK_TCK")


# ---- which programs a daemon starts -------------------------------------------------------------

# Loaded into the daemon, it writes one line for each program the daemon starts: the millisecond,
# then its words. A relay on the PATH would not do: `ps` is asked by its whole path, `/bin/ps`.
# A program looked up in the PATH is tried in each of its folders, by a start of the first kind
# from inside the second: `inside` has it said once.
RELAY = r"""
#include <fcntl.h>
#include <spawn.h>
#include <stdlib.h>
#include <string.h>
#include <sys/time.h>
#include <unistd.h>

static __thread int inside;

static void say(char *const argv[]) {
    const char *path = getenv("VOLEE_PERF_CALLS");
    char line[2048], digits[24];
    size_t at = 0;
    int count = 0;
    struct timeval now;
    if (!path || !argv || inside) return;
    gettimeofday(&now, NULL);
    long long ms = (long long)now.tv_sec * 1000 + now.tv_usec / 1000;
    do { digits[count++] = '0' + ms % 10; ms /= 10; } while (ms);
    while (count) line[at++] = digits[--count];
    for (int i = 0; argv[i] && at < sizeof line - 2; i++) {
        line[at++] = '\x1f';
        for (const char *c = argv[i]; *c && at < sizeof line - 2; c++)
            line[at++] = (*c == '\n' || *c == '\x1f') ? ' ' : *c;
    }
    line[at++] = '\n';
    int file = open(path, O_WRONLY | O_APPEND | O_CREAT, 0600);
    if (file >= 0) { (void)!write(file, line, at); close(file); }
}

/* The programs it starts must not load the relay themselves: a system program refuses it and
   ends, and what they start is not what the daemon starts. `kept` is `envp` without it. */
#define MOST 2048
static const char LOADS[] = "DYLD_INSERT_LIBRARIES=";

static char *const *without(char *const envp[], char *kept[MOST]) {
    int count = 0;
    if (!envp) return envp;
    for (int i = 0; envp[i]; i++) {
        if (count == MOST - 1) return envp;
        if (strncmp(envp[i], LOADS, sizeof LOADS - 1) != 0) kept[count++] = envp[i];
    }
    kept[count] = NULL;
    return kept;
}

static int spawn(pid_t *pid, const char *path, const posix_spawn_file_actions_t *acts,
                 const posix_spawnattr_t *attr, char *const argv[], char *const envp[]) {
    char *kept[MOST];
    say(argv);
    return posix_spawn(pid, path, acts, attr, argv, without(envp, kept));
}

static int spawnp(pid_t *pid, const char *file, const posix_spawn_file_actions_t *acts,
                  const posix_spawnattr_t *attr, char *const argv[], char *const envp[]) {
    char *kept[MOST];
    say(argv);
    inside = 1;
    int said = posix_spawnp(pid, file, acts, attr, argv, without(envp, kept));
    inside = 0;
    return said;
}

static int exec(const char *path, char *const argv[], char *const envp[]) {
    char *kept[MOST];
    say(argv);
    return execve(path, argv, without(envp, kept));
}

/* Only ever in a process that is about to be another program: its own environment may change. */
static int execp(const char *file, char *const argv[]) {
    say(argv);
    unsetenv("DYLD_INSERT_LIBRARIES");
    inside = 1;
    int said = execvp(file, argv);
    inside = 0;
    return said;
}

#define INSTEAD(mine, theirs) \
    __attribute__((used, section("__DATA,__interpose"))) \
    static const void *const instead_##theirs[2] = {(const void *)mine, (const void *)theirs};
INSTEAD(spawn, posix_spawn)
INSTEAD(spawnp, posix_spawnp)
INSTEAD(exec, execve)
INSTEAD(execp, execvp)
"""

_FOLDER = re.compile(r"(/private)?/tmp/volee-perf[^\s:=,]*")
_SESSION = re.compile(r"\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b")
_COMMIT = re.compile(r"\b[0-9a-f]{7,40}\b")


def kind(words):
    """One call without what changes from one to the next: the folder, the session, the commit and
    the numbers. Two calls of the same kind ask the same thing of another agent."""
    said = _FOLDER.sub("<folder>", " ".join(words))
    said = _COMMIT.sub("<commit>", _SESSION.sub("<session>", said))
    return re.sub(r"\d+", "N", said)


def calls(path, since, until):
    """How many times each kind of program was started between two moments, from what the relay
    wrote at `path`."""
    found = collections.Counter()
    if os.path.exists(path):
        with open(path, errors="replace") as file:
            for line in file:
                at, _, words = line.rstrip("\n").partition("\x1f")
                if at.isdigit() and since <= int(at) / 1000 < until:
                    found[kind(words.split("\x1f"))] += 1
    return found


# ---- where agents work --------------------------------------------------------------------------

def environment(root):
    """The least a program of the run needs: nothing of the person's, their PATH included."""
    env = {"HOME": os.path.join(root, "home"), "PATH": os.path.join(root, "bin") + ":/usr/bin:/bin",
           "SHELL": "/bin/sh", "LANG": "en_US.UTF-8", "TERM": "xterm-256color",
           "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_SYSTEM": "/dev/null"}
    for who in ("AUTHOR", "COMMITTER"):
        env.update({"GIT_{}_NAME".format(who): "Perf",
                    "GIT_{}_EMAIL".format(who): "perf@example.com"})
    return env


class Work:
    """Real repositories. Nothing a bench does changes them, so all those of a comparison share
    them: making them takes longer than what is measured. Used with `with`."""

    def __init__(self):
        self.root = tempfile.mkdtemp(prefix="volee-perf-work-", dir="/tmp")
        self.made = {}

    def __enter__(self):
        return self

    def __exit__(self, *_):
        shutil.rmtree(self.root, ignore_errors=True)

    def relay(self):
        """The library that notes each program a daemon starts, built once."""
        if sys.platform != "darwin":
            raise RuntimeError("the programs a daemon starts are counted only on macOS")
        path = os.path.join(self.root, "relay.dylib")
        if not os.path.exists(path):
            J.write_text(path + ".c", RELAY)
            subprocess.run(["cc", "-O1", "-dynamiclib", "-o", path, path + ".c"], check=True)
        return path

    def git(self, cwd, *words):
        done = subprocess.run(["git", *words], env=environment(self.root), cwd=cwd,
                              capture_output=True, text=True, check=False)
        if done.returncode != 0:
            raise RuntimeError("git {}: {}".format(words[0], done.stderr.strip()))

    def repository(self, name, workers):
        """A repository and a worktree with a commit and a change for each worker."""
        if (name, workers) in self.made:
            return self.made[name, workers]
        path = os.path.join(self.root, "{}-of-{}".format(name, workers))
        os.makedirs(path)
        for n in range(20):
            J.write_text(os.path.join(path, "part{}.txt".format(n)), "line\n" * 40)
        self.git(path, "init", "-q", "-b", "main")
        self.git(path, "add", "-A")
        self.git(path, "commit", "-q", "-m", "init")
        trees = []
        for n in range(workers):
            tree = "{}-{}".format(path, n)
            self.git(path, "worktree", "add", "-q", "-b", "{}-{}".format(name, n), tree)
            J.write_text(os.path.join(tree, "part{}.txt".format(n % 20)), "other\n" * 30)
            self.git(tree, "commit", "-q", "-am", "work")
            J.write_text(os.path.join(tree, "part0.txt"), "again\n" * 10)
            trees.append(tree)
        self.made[name, workers] = path, trees
        return path, trees


# ---- one volee ----------------------------------------------------------------------------------

class Bench:
    """One volee, from an empty home to its end. Used with `with`. `counted` notes each program
    its daemon starts (`called`), and only its daemon."""

    def __init__(self, binary, work, seed=1, counted=False):
        self.binary, self.work, self.counted = binary, work, counted
        # Short: the path of a socket has at most 104 characters.
        self.root = tempfile.mkdtemp(prefix="volee-perf-", dir="/tmp")
        self.port = J.free_port()
        self.daemon, self.interface, self.asked = None, None, 0
        for name in ("bin", "config", "state", "home", "claude", "run"):
            os.mkdir(os.path.join(self.root, name))
        self.state = os.path.join(self.root, "state")
        self.database = os.path.join(self.state, "volee.db")
        self.output = os.path.join(self.root, "written")
        self.calls = os.path.join(self.root, "calls")
        self.tmux_name = os.path.basename(self.root)
        self.env = dict(environment(self.root),
                        CLAUDE_CONFIG_DIR=os.path.join(self.root, "claude"),
                        XDG_RUNTIME_DIR=os.path.join(self.root, "run"),
                        VOLEE_CONFIG_DIR=os.path.join(self.root, "config"),
                        VOLEE_STATE_DIR=self.state, VOLEE_AGENT_REGISTRY="",
                        VOLEE_BIRDS_AFTER_MS="0")
        # What the interface takes for the installed volee, whose version it asks.
        os.symlink(binary, os.path.join(self.root, "bin", "volee"))
        J.write_text(os.path.join(self.root, "config", "config.lua"),
                     "return {{\n  hooks = {{ port = {} }},\n"
                     "  notifications = {{ enabled = false }},\n  sound = {{ enabled = false }},\n"
                     "  review = {{ enabled = false }},\n  descriptions = {{ enabled = false }},\n"
                     "  reports = {{ wake = false }},\n}}\n".format(self.port))
        self.claude = fakeclaude.Claude(self.env["CLAUDE_CONFIG_DIR"],
                                        os.path.join(self.root, "bin"), self.env, seed)
        self.agents = self.claude.agents

    def __enter__(self):
        return self

    def __exit__(self, *_):
        if self.interface:
            self.tmux("kill-server")
        self.claude.end()
        if self.daemon:
            ours.send(self.daemon, signal.SIGTERM)
            try:
                self.daemon.wait(timeout=15)
            except subprocess.TimeoutExpired:
                ours.send(self.daemon, signal.SIGKILL)
                self.daemon.wait()
        shutil.rmtree(self.root, ignore_errors=True)

    # The programs

    def run(self, *command, cwd=None):
        done = subprocess.run(command, env=self.env, cwd=cwd or self.root, capture_output=True,
                              text=True, check=False)
        if done.returncode != 0:
            raise RuntimeError("{}: {}".format(" ".join(command[:4]), done.stderr.strip()))
        return done.stdout

    def tmux(self, *words):
        # The server lives as long as the run: it is found by its name, in /tmp as by default.
        return subprocess.run(["tmux", "-L", self.tmux_name, "-f", "/dev/null", *words],
                              env=dict(self.env, PATH=os.environ["PATH"]), capture_output=True,
                              text=True, check=False).stdout.strip()

    def start_daemon(self):
        env = self.env
        if self.counted:
            env = dict(env, DYLD_INSERT_LIBRARIES=self.work.relay(), VOLEE_PERF_CALLS=self.calls)
        with open(os.path.join(self.root, "daemon.log"), "a") as log:
            self.daemon = subprocess.Popen([self.binary, "daemon", "run"], env=env,
                                           cwd=self.root, stdout=log, stderr=log)
        until = time.time() + 20
        while time.time() < until and self.daemon.poll() is None:
            try:
                connection = http.client.HTTPConnection("127.0.0.1", self.port, timeout=1)
                connection.request("GET", "/healthz")
                if connection.getresponse().status == 200:
                    self.token = J.read_text(os.path.join(self.state, "hook-token")).strip()
                    return
            except OSError:
                time.sleep(0.05)
        raise RuntimeError("the daemon did not start:\n" + J.read_text(log.name))

    def start_interface(self):
        """volee in a terminal of tmux. It is not told of tmux, or it would look for the panes of
        its agents there: what it does for tmux is not what is measured. A window has the PATH of
        the server, which is the person's: it is given the one of the run."""
        self.tmux("new-session", "-d", "-s", "perf", "-x", str(COLS), "-y", str(ROWS), "-c",
                  self.root, "exec env -u TMUX -u TMUX_PANE PATH='{}' '{}'".format(self.env["PATH"],
                                                                        self.binary))
        self.interface = int(self.tmux("display-message", "-p", "-t", "perf", "#{pane_pid}"))
        self.tmux("pipe-pane", "-O", "-t", "perf", "exec cat >> '{}'".format(self.output))

    def screen(self):
        return self.tmux("capture-pane", "-p", "-t", "perf")

    def called(self, since, until):
        """`{kind: times}` of the programs the daemon started between two moments."""
        return calls(self.calls, since, until)

    def written(self):
        return os.path.getsize(self.output) if os.path.exists(self.output) else 0

    # The agents

    def people(self, count):
        """`count` agents: a lead, missions of three workers, and who is left on their own."""
        lead_home, _ = self.work.repository("lead", 0)
        self.lead = self.add(lead_home, "lead")
        self.record(self.lead, "lead")
        number = 0
        while len(self.agents) < count:
            workers = min(3, count - len(self.agents))
            path, trees = self.work.repository("project{}".format(number), workers)
            if workers == 3:
                self.mission("mission-{}".format(number), path)
            for tree in trees:
                agent = self.add(tree)
                if workers == 3:
                    self.record(agent, "worker", mission="mission-{}".format(number),
                                parent=self.lead.session)
            number += 1

    def add(self, cwd, name=None):
        agent = self.claude.add(cwd, name)
        for _ in range(20):
            agent.write("user", 800)
            agent.write("assistant", 4_000)
        self.post(*agent.start(), pid=agent.process.pid)
        return agent

    def ask(self, method, params):
        """One call on the daemon's socket, as the person: `perf.py` has their terminal."""
        self.asked += 1
        with socket.socket(socket.AF_UNIX) as client:
            client.settimeout(20)
            client.connect(os.path.join(self.state, "volee.sock"))
            client.sendall((json.dumps({"jsonrpc": "2.0", "id": self.asked, "method": method,
                                        "params": params}) + "\n").encode())
            for line in client.makefile("rb"):
                said = json.loads(line)
                if said.get("id") == self.asked:
                    if "error" in said:
                        raise RuntimeError("{}: {}".format(method, said["error"]))
                    return said.get("result")
        raise RuntimeError(method + ": no answer")

    def record(self, agent, kind, **more):
        self.ask("records.put", dict({"id": agent.session, "kind": kind, "name": agent.name,
                                      "session_id": agent.session, "cwd": agent.cwd,
                                      "task": "Do the part of " + agent.name}, **more))

    def launch(self, name, repository, **more):
        """A worker as `volee launch worker` starts one: the daemon gives it its place on the
        branch of its mission, it starts there, and then volee is told its session."""
        said = dict({"id": str(uuid.uuid4()), "kind": "worker", "name": name, "cwd": repository,
                     "task": "Do the part of " + name, "parent": self.lead.session}, **more)
        given = self.ask("mission.seat", said)
        seat = given["seat"]
        if seat["own"]:  # `claude -w` makes that one.
            self.work.git(repository, "worktree", "add", "-q", "-b", "worktree-" + name,
                          seat["folder"], seat["branch"])
        agent = self.add(seat["folder"], name)
        self.ask("records.put", dict(given, session_id=agent.session))
        return agent

    def mission(self, name, cwd):
        self.ask("records.put", {"id": name, "kind": "mission", "name": name, "session_id": name,
                                 "mission": name, "objective": "Carry " + name + " to its end",
                                 "parent": self.lead.session, "cwd": cwd, "no_session": True})

    # What is posted and what it takes

    def post(self, event, body, pid=None):
        """Posts one hook and returns the milliseconds it waited for its answer."""
        began = time.perf_counter()
        fakeclaude.post(self.port, self.token, event, body, pid)
        return (time.perf_counter() - began) * 1000

    def play(self, planned, on_time=True):
        """Posts `[(second, agent, event, body), ...]`, each at its time, and returns how long each
        hook waited. Several wait at once, as those of several agents do."""
        began, waits = time.perf_counter(), []
        with concurrent.futures.ThreadPoolExecutor(16) as posting:
            for at, agent, event, body in planned:
                if on_time:
                    time.sleep(max(0.0, began + at - time.perf_counter()))
                if event == "PreToolUse":
                    agent.write("assistant", 1_500)
                waits.append(posting.submit(self.post, event, body))
            return [one.result() for one in waits]

    def appears(self, marks, seen, patience):
        """Those of `marks` that are written to the terminal after its byte `seen`, as soon as one
        is when there is only one, else once `patience` is over."""
        until, text, found = time.perf_counter() + patience, b"", []
        with open(self.output, "rb") as file:
            file.seek(seen)
            while time.perf_counter() < until:
                text += file.read()
                found = [mark for mark in marks if mark.encode() in text]
                if found and len(marks) == 1:
                    break
                time.sleep(0.002)
        return found

    def time_to_screen(self, agent, patience=3.0):
        """Milliseconds from a hook sent to its text written to the terminal, or None."""
        mark, (event, body) = agent.ask_shown()
        seen, began = self.written(), time.perf_counter()
        self.post(event, body)
        if self.appears([mark], seen, patience):
            return (time.perf_counter() - began) * 1000
        return None

    def follow(self, seen):
        """Adds to `seen` each snapshot sent to an interface, `(time, {session: state})`, until
        the daemon ends."""
        with socket.socket(socket.AF_UNIX) as client:
            client.connect(os.path.join(self.state, "volee.sock"))
            client.sendall(b'{"jsonrpc":"2.0","id":1,"method":"ui.subscribe","params":{}}\n')
            try:
                for line in client.makefile("rb"):
                    at, said = time.time(), json.loads(line)
                    now = said.get("params") or said.get("result") or {}
                    if now.get("agents") is not None:
                        seen.append((at, {one["session_id"]: (one.get("state") or {}).get("state")
                                          for one in now["agents"]}))
            except OSError:
                pass

    def stored(self):
        """`(events, bytes)` of the database, what its log still holds included."""
        store = sqlite3.connect("file:{}?mode=ro".format(self.database), uri=True)
        try:
            events = store.execute("SELECT count(*) FROM hook_events").fetchone()[0]
            pages = store.execute("PRAGMA page_count").fetchone()[0]
            free = store.execute("PRAGMA freelist_count").fetchone()[0]
            return events, (pages - free) * store.execute("PRAGMA page_size").fetchone()[0]
        finally:
            store.close()
