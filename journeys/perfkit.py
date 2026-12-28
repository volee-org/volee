"""What `perf.py` measures with: a volee of its own among agents that do not exist.

`Bench` is one daemon in a home, a state directory, a socket and a hook port of its own, with the
agents of `fakeclaude.py` in real git worktrees. No model is called and no account is read.
"""
import concurrent.futures
import ctypes
import http.client
import json
import os
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time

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
    say), and megabytes it holds now."""
    if sys.platform == "darwin":
        told = _Usage()
        if _LIBC.proc_pid_rusage(int(pid), 4, ctypes.byref(told)) != 0:
            raise RuntimeError("process {} is gone".format(pid))
        seconds = _BASE.up / _BASE.down / 1e9
        return {"cpu": (told.user + told.system) * seconds,
                "children": (told.child_user + told.child_system) * seconds,
                "instructions": told.instructions / 1e6,
                "memory": told.footprint / 1e6}
    with open("/proc/{}/stat".format(pid)) as file:
        fields = file.read().rpartition(")")[2].split()
    tick = os.sysconf("SC_CLK_TCK")
    with open("/proc/{}/statm".format(pid)) as file:
        pages = int(file.read().split()[1])
    return {"cpu": (int(fields[11]) + int(fields[12])) / tick,
            "children": (int(fields[13]) + int(fields[14])) / tick,
            "instructions": None, "memory": pages * os.sysconf("SC_PAGE_SIZE") / 1e6}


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


# ---- one volee ----------------------------------------------------------------------------------

class Bench:
    """One volee, from an empty home to its end. Used with `with`."""

    def __init__(self, binary, seed=1):
        self.binary = binary
        # Short: the path of a socket has at most 104 characters.
        self.root = tempfile.mkdtemp(prefix="volee-perf-", dir="/tmp")
        self.port = J.free_port()
        self.daemon, self.interface, self.asked = None, None, 0
        for name in ("bin", "config", "state", "home", "claude", "run", "work"):
            os.mkdir(os.path.join(self.root, name))
        self.state = os.path.join(self.root, "state")
        self.database = os.path.join(self.state, "volee.db")
        self.output = os.path.join(self.root, "written")
        self.tmux_name = os.path.basename(self.root)
        self.env = {"HOME": os.path.join(self.root, "home"),
                    "PATH": os.path.join(self.root, "bin") + ":/usr/bin:/bin",
                    "SHELL": "/bin/sh", "LANG": "en_US.UTF-8", "TERM": "xterm-256color",
                    "CLAUDE_CONFIG_DIR": os.path.join(self.root, "claude"),
                    "XDG_RUNTIME_DIR": os.path.join(self.root, "run"),
                    "VOLEE_CONFIG_DIR": os.path.join(self.root, "config"),
                    "VOLEE_STATE_DIR": self.state, "VOLEE_AGENT_REGISTRY": "",
                    "VOLEE_BIRDS_AFTER_MS": "0",
                    "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_SYSTEM": "/dev/null"}
        for who in ("AUTHOR", "COMMITTER"):
            self.env.update({"GIT_{}_NAME".format(who): "Perf",
                             "GIT_{}_EMAIL".format(who): "perf@example.com"})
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
        with open(os.path.join(self.root, "daemon.log"), "a") as log:
            self.daemon = subprocess.Popen([self.binary, "daemon", "run"], env=self.env,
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
        its agents there: what it does for tmux is not what is measured."""
        self.tmux("new-session", "-d", "-s", "perf", "-x", str(COLS), "-y", str(ROWS), "-c",
                  self.root, "exec env -u TMUX -u TMUX_PANE '{}'".format(self.binary))
        self.interface = int(self.tmux("display-message", "-p", "-t", "perf", "#{pane_pid}"))
        self.tmux("pipe-pane", "-O", "-t", "perf", "exec cat >> '{}'".format(self.output))

    def screen(self):
        return self.tmux("capture-pane", "-p", "-t", "perf")

    def written(self):
        return os.path.getsize(self.output) if os.path.exists(self.output) else 0

    # The agents

    def repository(self, name, workers):
        """A repository and a worktree with a commit and a change for each worker."""
        path = os.path.join(self.root, "work", name)
        os.makedirs(path)
        for n in range(20):
            J.write_text(os.path.join(path, "part{}.txt".format(n)), "line\n" * 40)
        self.run("git", "init", "-q", "-b", "main", cwd=path)
        self.run("git", "add", "-A", cwd=path)
        self.run("git", "commit", "-q", "-m", "init", cwd=path)
        trees = []
        for n in range(workers):
            tree = os.path.join(self.root, "work", "{}-{}".format(name, n))
            self.run("git", "worktree", "add", "-q", "-b", "{}-{}".format(name, n), tree, cwd=path)
            J.write_text(os.path.join(tree, "part{}.txt".format(n % 20)), "other\n" * 30)
            self.run("git", "commit", "-q", "-am", "work", cwd=tree)
            J.write_text(os.path.join(tree, "part0.txt"), "again\n" * 10)
            trees.append(tree)
        return path, trees

    def people(self, count):
        """`count` agents: a lead, missions of three workers, and who is left on their own."""
        lead_home, _ = self.repository("lead", 0)
        self.lead = self.add(lead_home, "lead")
        self.record(self.lead, "lead")
        number = 0
        while len(self.agents) < count:
            workers = min(3, count - len(self.agents))
            path, trees = self.repository("project{}".format(number), workers)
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

    def time_to_screen(self, agent, patience=3.0):
        """Milliseconds from a hook sent to its text written to the terminal, or None."""
        mark, (event, body) = agent.ask_shown()
        mark, seen = mark.encode(), self.written()
        began = time.perf_counter()
        self.post(event, body)
        with open(self.output, "rb") as file:
            file.seek(seen)
            text = b""
            while time.perf_counter() - began < patience:
                text += file.read()
                if mark in text:
                    return (time.perf_counter() - began) * 1000
                time.sleep(0.002)
        return None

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
