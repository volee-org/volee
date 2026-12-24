#!/usr/bin/env python3
"""What the daemon costs while agents work: its own processor time, on a bench of its own.

    python3 scripts/bench-daemon.py target/release/volee [--sessions 25] [--events 1600]

It starts the binary with a state directory, a configuration and a hook port of its own under
a temporary directory, and a fake `claude` that lists sessions and does nothing else, over a
database filled as a week of work would (about 60 MB). It then posts hooks at a steady rate,
with an interface subscribed, and reads the processor time of the daemon alone (the programs it
starts are not counted). Nothing of the person's is read, and the daemon is stopped at the end.
"""
import argparse
import json
import os
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request

FAKE = """#!/bin/sh
case "$*" in
  *--version*) echo "2.1.358 (Claude Code)";;
  *agents*) cat "{listing}";;
esac
"""


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def body(session, cwd, event, index):
    """A hook of the size Claude Code sends: a tool call carries what it wrote or read."""
    said = {"session_id": session, "cwd": cwd, "hook_event_name": event,
            "transcript_path": "/nowhere", "permission_mode": "auto"}
    if event == "UserPromptSubmit":
        said["prompt"] = "Do step {} of the work, and say when it is done.".format(index)
    elif event == "Stop":
        said.update(last_assistant_message="Step {} is done.".format(index), background_tasks=[])
    elif event == "SessionStart":
        said.update(source="startup", model="claude-opus-5-6")
    else:
        said.update(tool_name="Bash", tool_input={"command": "cargo test --package p{}".format(index)})
        if event == "PostToolUse":
            said["tool_response"] = {"stdout": "test result: ok. " * 160, "stderr": ""}
    return said


def turn():
    """The events of one turn, for ever."""
    while True:
        yield "UserPromptSubmit"
        for _ in range(9):
            yield "PreToolUse"
            yield "PostToolUse"
        yield "Stop"


def cpu_seconds(pid):
    text = subprocess.run(["ps", "-o", "time=", "-p", str(pid)], capture_output=True, text=True,
                          check=True).stdout.strip()
    total = 0.0
    for part in text.replace("-", ":").split(":"):
        total = total * 60 + float(part)
    return total


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("volee")
    parser.add_argument("--sessions", type=int, default=25)
    parser.add_argument("--events", type=int, default=1600, help="stored events per session")
    parser.add_argument("--rate", type=float, default=4, help="hooks per second")
    parser.add_argument("--seconds", type=float, default=20)
    args = parser.parse_args()
    root = tempfile.mkdtemp(prefix="volee-bench-", dir="/tmp")
    port = free_port()
    for name in ("bin", "config", "state", "home", "work"):
        os.mkdir(os.path.join(root, name))
    cwd = os.path.join(root, "work")
    ids = ["bench{:03}-0000-4000-8000-000000000000".format(n) for n in range(args.sessions)]
    listing = os.path.join(root, "listing.json")
    with open(listing, "w") as out:
        json.dump([{"sessionId": one, "name": "agent-{}".format(n), "cwd": cwd, "pid": 900000 + n,
                    "kind": "interactive", "status": "busy", "startedAt": 1}
                   for n, one in enumerate(ids)], out)
    claude = os.path.join(root, "bin", "claude")
    with open(claude, "w") as out:
        out.write(FAKE.format(listing=listing))
    os.chmod(claude, 0o755)
    with open(os.path.join(root, "config", "config.lua"), "w") as out:
        out.write("return {{ hooks = {{ port = {} }}, notifications = {{ enabled = false }},\n"
                  "  review = {{ enabled = false }}, descriptions = {{ enabled = false }} }}\n"
                  .format(port))
    env = {"HOME": os.path.join(root, "home"), "PATH": os.path.join(root, "bin") + ":/usr/bin:/bin",
           "VOLEE_CONFIG_DIR": os.path.join(root, "config"),
           "VOLEE_STATE_DIR": os.path.join(root, "state")}
    volee = os.path.abspath(args.volee)
    database = os.path.join(root, "state", "volee.db")
    daemon = None

    def start():
        nonlocal daemon
        with open(os.path.join(root, "daemon.log"), "a") as log:
            daemon = subprocess.Popen([volee, "daemon", "run"], env=env, cwd=root, stdout=log,
                                      stderr=log)
        for _ in range(100):
            try:
                urllib.request.urlopen("http://127.0.0.1:{}/healthz".format(port), timeout=1).read()
                return
            except OSError:
                time.sleep(0.1)
        raise SystemExit("the daemon did not start:\n" + open(log.name).read())

    def stop():
        if daemon and daemon.poll() is None:
            daemon.send_signal(signal.SIGTERM)
            daemon.wait(timeout=10)

    try:
        # The daemon makes its own database; the week of events goes in while it is stopped.
        start()
        stop()
        store = sqlite3.connect(database)
        now = int(time.time() * 1000)
        kinds = {one: turn() for one in ids}
        for index in range(args.events):
            for one in ids:
                event = "SessionStart" if index == 0 else next(kinds[one])
                store.execute(
                    "INSERT INTO hook_events (received_at, event, session_id, cwd, payload)"
                    " VALUES (?, ?, ?, ?, ?)",
                    (now - (args.events - index) * 60_000, event, one, cwd,
                     json.dumps(body(one, cwd, event, index), separators=(",", ":"))))
        store.commit()
        store.close()
        size = os.path.getsize(database) / 1e6
        with open(os.path.join(root, "state", "hook-token")) as held:
            token = held.read().strip()
        began = time.time()
        start()
        # An interface that reads every snapshot, as the terminal's does.
        snapshots, first = [0], threading.Event()
        window = socket.socket(socket.AF_UNIX)
        window.connect(os.path.join(root, "state", "volee.sock"))
        window.sendall(b'{"jsonrpc":"2.0","id":1,"method":"ui.subscribe","params":{}}\n')

        def read():
            for _ in window.makefile("rb"):
                snapshots[0] += 1
                first.set()

        threading.Thread(target=read, daemon=True).start()
        first.wait(30)
        ready = time.time() - began
        time.sleep(4)
        start_up = cpu_seconds(daemon.pid)

        def measure(rate):
            before, clock, posted = cpu_seconds(daemon.pid), time.time(), 0
            while time.time() - clock < args.seconds:
                if rate:
                    one = ids[posted % len(ids)]
                    event = next(kinds[one])
                    request = urllib.request.Request(
                        "http://127.0.0.1:{}/hooks/{}".format(port, event),
                        json.dumps(body(one, cwd, event, posted)).encode(),
                        {"Authorization": "Bearer " + token, "Content-Type": "application/json"})
                    urllib.request.urlopen(request, timeout=10).read()
                    posted += 1
                    time.sleep(max(0, clock + posted / rate - time.time()))
                else:
                    time.sleep(0.5)
            return 100 * (cpu_seconds(daemon.pid) - before) / (time.time() - clock)

        quiet = measure(0)
        busy = measure(args.rate)
        memory = int(subprocess.run(["ps", "-o", "rss=", "-p", str(daemon.pid)], capture_output=True,
                                    text=True, check=True).stdout) / 1024
        print("{} sessions, {} events, {:.0f} MB".format(args.sessions,
                                                          args.sessions * args.events, size))
        print("first snapshot after {:.1f} s, {:.2f} s of processor to start".format(ready, start_up))
        print("quiet: {:.1f} % of a core".format(quiet))
        print("{:g} hooks/s: {:.1f} % of a core, {} snapshots, {:.0f} MB resident".format(
            args.rate, busy, snapshots[0], memory))
    finally:
        stop()
        shutil.rmtree(root, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
