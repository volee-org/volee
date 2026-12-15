#!/usr/bin/env python3
"""Measures the terminal interface, in a pty of its own, against its targets:
first full screen under 50 ms with the daemon running (under 500 ms when it has
to be started), no byte written while nothing changes, under 0.1 s of CPU over
10 idle minutes and under 20 MB resident with 50 agents.

    scripts/tui-measure.py <volee binary> [--idle-seconds N]

The daemon is a stand-in that serves one snapshot of 50 agents and then stays
quiet, so that what is measured is the interface alone. The start with a
stopped daemon uses the real binary's own daemon, in temporary directories.
"""

import json
import os
import pty
import select
import shutil
import signal
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time


def snapshot():
    now = int(time.time() * 1000)
    agents = [
        {
            "session_id": f"s{i}",
            "name": f"agent-{i:02}",
            "place": "own",
            "state": {"state": "idle"},
            # Hours old: the shown ages do not move during the run.
            "since": now - 5 * 3600_000 - 60_000,
            "alive": True,
            "background": False,
            "cwd": "/work/app",
            "repo": "app",
            "branch": f"feat/{i}",
            "model": "Opus 5.5",
            "context_percent": 30,
            "subagents": [],
            "parent": None,
            "mission": None,
            "objective": None,
            "waiting_for": None,
            "pid": None,
            "base": None,
            "changes": None,
            "finished": False,
            "doing": None,
        }
        for i in range(50)
    ]
    return {"revision": 1, "updated_at": now, "error": None, "agents": agents, "decisions": []}


def serve(path):
    listener = socket.socket(socket.AF_UNIX)
    listener.bind(path)
    listener.listen()
    held = []

    status = {
        "agents": 0, "forge": None, "harnesses": [], "last_seq": None, "pid": os.getpid(),
        "protocol": 1, "repos": [], "started_at": 0, "version": "stand-in",
    }

    def answer(conn):
        for line in conn.makefile():
            request = json.loads(line)
            method = request["method"]
            result = status if method == "daemon.status" else snapshot()
            reply = {"jsonrpc": "2.0", "id": request["id"], "result": result}
            conn.sendall((json.dumps(reply) + "\n").encode())

    def loop():
        while True:
            conn, _ = listener.accept()
            held.append(conn)
            threading.Thread(target=answer, args=(conn,), daemon=True).start()

    threading.Thread(target=loop, daemon=True).start()


class Interface:
    def __init__(self, binary, env):
        self.started = time.monotonic()
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.environ.clear()
            os.environ.update(env)
            os.execv(binary, [binary])
        import fcntl
        import struct
        import termios

        fcntl.ioctl(self.fd, termios.TIOCSWINSZ, struct.pack("HHHH", 50, 190, 0, 0))
        self.output = b""

    def read(self, seconds):
        got = b""
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            ready, _, _ = select.select([self.fd], [], [], max(0, end - time.monotonic()))
            if not ready:
                break
            try:
                chunk = os.read(self.fd, 65536)
            except OSError:
                break
            if not chunk:
                break
            got += chunk
        self.output += got
        return got

    def until(self, text, seconds=10):
        """Milliseconds from the start to `text` on the terminal."""
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            ready, _, _ = select.select([self.fd], [], [], 0.001)
            if ready:
                self.output += os.read(self.fd, 65536)
                if text in self.output:
                    return (time.monotonic() - self.started) * 1000
        raise SystemExit(f"never saw {text!r}: {self.output[-500:]!r}")

    def ps(self, column):
        out = subprocess.check_output(["ps", "-o", f"{column}=", "-p", str(self.pid)])
        return out.decode().strip()

    def cpu_seconds(self):
        parts = self.ps("time").split(":")
        return sum(float(p) * 60**i for i, p in enumerate(reversed(parts)))

    def close(self):
        os.kill(self.pid, signal.SIGKILL)
        # Closed first: on macOS a child does not end while what it wrote to
        # its terminal is not read.
        os.close(self.fd)
        os.waitpid(self.pid, 0)


def directories(root):
    env = {
        "HOME": os.environ["HOME"],
        "PATH": os.environ["PATH"],
        "TERM": "xterm-256color",
        "VOLEE_CONFIG_DIR": f"{root}/config",
        "VOLEE_STATE_DIR": f"{root}/state",
        "VOLEE_SOCKET": f"{root}/v.sock",
    }
    for name in ("config", "state"):
        os.makedirs(f"{root}/{name}")
    return env


def main():
    binary = os.path.abspath(sys.argv[1])
    idle = 600
    if "--idle-seconds" in sys.argv:
        idle = int(sys.argv[sys.argv.index("--idle-seconds") + 1])
    root = tempfile.mkdtemp(prefix="vm", dir="/tmp")
    try:
        os.makedirs(f"{root}/fake")
        env = directories(f"{root}/fake")
        serve(env["VOLEE_SOCKET"])
        starts = []
        for _ in range(10):
            screen = Interface(binary, {**env})
            starts.append(screen.until(b"agent-07"))
            screen.close()
        print(f"start, daemon running: median {statistics.median(starts):.1f} ms, max {max(starts):.1f} ms (target < 50 ms)")

        screen = Interface(binary, {**env})
        screen.until(b"agent-07")
        screen.read(2)
        cpu = screen.cpu_seconds()
        written = len(screen.read(idle))
        used = screen.cpu_seconds() - cpu
        rss = int(screen.ps("rss")) / 1024
        screen.close()
        print(f"idle {idle} s: {used:.2f} s of CPU (target < 0.1 s over 600 s), {written} bytes written (target 0)")
        print(f"memory with 50 agents: {rss:.1f} MB (target < 20 MB)")

        stopped = []
        for index in range(5):
            env = directories(f"{root}/real{index}")
            with open(f"{root}/real{index}/config/config.lua", "w") as config:
                with socket.socket() as probe:
                    probe.bind(("127.0.0.1", 0))
                    config.write(f"return {{ hooks = {{ port = {probe.getsockname()[1]} }} }}\n")
            screen = Interface(binary, env)
            stopped.append(screen.until(b"VOLEE", 30))
            screen.close()
            subprocess.run([binary, "daemon", "stop"], env=env, check=False, capture_output=True)
        print(f"start, daemon stopped: median {statistics.median(stopped):.0f} ms, max {max(stopped):.0f} ms (target < 500 ms)")
    finally:
        shutil.rmtree(root, ignore_errors=True)


if __name__ == "__main__":
    main()
