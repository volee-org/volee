"""A Claude Code that does not exist, for a script that needs agents and no model.

`Claude` is the account: a program named `claude` that answers `--version` and `agents`, and the
sessions it lists. An `Agent` is one session: a program that sleeps stands for it, and it makes the
hooks and writes the transcript that Claude Code would. `post` sends a hook to a daemon. Nothing
here knows what is measured or checked with it.
"""
import http.client
import json
import os
import random
import signal
import string
import subprocess
import time
import uuid

import ours

SCRIPT = """#!/bin/sh
case "$*" in
  *--version*) echo "2.1.358 (Claude Code)";;
  *agents*) echo >> "{listing}.asked"; /bin/sleep {takes}; cat "{listing}";;
esac
"""

# How long the real one takes to list its sessions, in seconds: 0.10 to 0.14, measured five times.
LISTING_TAKES = 0.14


# ---- what an agent sends ------------------------------------------------------------------------

def _words(rng, size):
    """Text that compresses about as the output of a program does."""
    line = " ".join(rng.choice(_VOCABULARY) for _ in range(400)) + "\n"
    return (line * (size // len(line) + 1))[:size]


_VOCABULARY = ["".join(random.Random(n).choices(string.ascii_lowercase, k=3 + n % 8))
               for n in range(900)]


def _result_size(rng):
    """Most results are short, a few are long: a log-normal law around a kilobyte."""
    return int(min(90_000, rng.lognormvariate(7.0, 1.4)))


def tool_call(rng, index):
    """A call and its result: `(tool, input, response)`. One in twenty-five reads a picture."""
    dice = rng.random()
    if dice < 0.04:
        size = rng.randrange(100_000, 400_000)
        return ("Read", {"file_path": "/work/shot-{}.png".format(index)},
                {"type": "image", "file": {"type": "image/png",
                                           "base64": "%0*x" % (size, rng.getrandbits(4 * size))}})
    if dice < 0.15:
        text = _words(rng, _result_size(rng) * 3)
        return ("Read", {"file_path": "/work/src/part{}.rs".format(index % 40)},
                {"type": "text", "file": {"content": text, "numLines": text.count("\n")}})
    if dice < 0.25:
        old, new = _words(rng, 300), _words(rng, 400)
        path = "/work/src/part{}.rs".format(index % 40)
        return ("Edit", {"file_path": path, "old_string": old, "new_string": new},
                {"filePath": path, "oldString": old, "newString": new})
    return ("Bash", {"command": "cargo test --package part{} -- {}".format(
                         index % 40, _words(rng, rng.randrange(20, 500)).strip()),
                     "description": "Test part {}".format(index % 40)},
            {"stdout": _words(rng, _result_size(rng)), "stderr": "", "interrupted": False})


class Agent:
    """One session: where it works, the program that stands for it, what it does next."""

    def __init__(self, claude, number, cwd, name=None):
        self.claude, self.number, self.cwd = claude, number, cwd
        self.name = name or "agent-{}".format(number)
        self.rng = random.Random(number)
        # Of its own: what is asked to time the screen must not change what the agent does next.
        self.probing = random.Random(-1 - number)
        self.started = int(time.time() * 1000)
        self.busy, self.steps, self.probe = False, 0, "?" * 10
        self.process = self.program()
        self.begin()

    def program(self):
        # The folder of the run in its environment proves that it is the run's (`ours.py`).
        return subprocess.Popen(["/bin/sleep", "86400"], env=self.claude.env, cwd=self.cwd)

    def begin(self):
        """A new session in the same program, as at the start and after `/clear`."""
        self.session = str(uuid.UUID(int=self.claude.rng.getrandbits(128), version=4))
        folder = "".join(c if c.isalnum() else "-" for c in self.cwd)
        self.transcript = os.path.join(self.claude.folder, "projects", folder,
                                       self.session + ".jsonl")
        os.makedirs(os.path.dirname(self.transcript), exist_ok=True)

    def end(self):
        ours.send(self.process, signal.SIGTERM)
        self.process.wait()

    def clear(self):
        """A new session after `/clear`: its transcript says which one it goes on from."""
        before = self.session
        self.begin()
        with open(self.transcript, "w") as file:
            file.write(json.dumps({"type": "derived-from", "sessionId": self.session,
                                   "sessions": [{"id": before, "via": "clear"}]}) + "\n")

    def listed(self):
        return {"sessionId": self.session, "id": self.session[:8], "name": self.name,
                "cwd": self.cwd, "pid": self.process.pid, "kind": "interactive",
                "status": "busy" if self.busy else "idle", "startedAt": self.started}

    def body(self, event, **more):
        said = {"session_id": self.session, "cwd": self.cwd, "hook_event_name": event,
                "transcript_path": self.transcript, "permission_mode": "auto"}
        said.update(more)
        return event, json.dumps(said).encode()

    def start(self, source="startup"):
        return self.body("SessionStart", source=source, model="claude-opus-5-6")

    def write(self, kind, size):
        """A line of the transcript, as Claude Code adds them."""
        line = {"type": kind, "sessionId": self.session, "cwd": self.cwd,
                "message": {"role": kind, "content": [{"type": "text",
                                                       "text": _words(self.rng, size)}]}}
        if kind == "assistant":
            # As Claude Code 2.1.358 writes it: the kind of each write to the cache is said.
            line["message"].update(model="claude-opus-5-6", usage={
                "input_tokens": 2, "cache_creation_input_tokens": 500,
                "cache_read_input_tokens": 20_000 + 700 * self.steps, "output_tokens": 300,
                "cache_creation": {"ephemeral_5m_input_tokens": 0,
                                   "ephemeral_1h_input_tokens": 500}})
        with open(self.transcript, "a") as file:
            file.write(json.dumps(line) + "\n")

    def next(self):
        """What it sends next, `[(event, body), ...]`: a prompt, nine calls, the end of a turn."""
        step, self.steps = self.steps % 11, self.steps + 1
        if step == 0:
            self.busy = True
            return [self.body("UserPromptSubmit", prompt="Go on with step {}. {}".format(
                self.steps, _words(self.rng, 300)))]
        if step == 10:
            self.busy = False
            return [self.body("Stop", last_assistant_message="Step {} is done. {}".format(
                self.steps, _words(self.rng, 900)), background_tasks=[])]
        tool, given, response = tool_call(self.rng, self.steps)
        call = "toolu_{:024x}".format(self.rng.getrandbits(96))
        return [self.body("PreToolUse", tool_name=tool, tool_input=given, tool_use_id=call),
                self.body("PostToolUse", tool_name=tool, tool_input=given, tool_use_id=call,
                          tool_response=response)]

    def ask_shown(self):
        """A call whose text has no character in common with the last one, place by place: the
        interface only writes what changed, so all of it is written, in one piece."""
        self.probe = "".join(self.probing.choice([c for c in string.ascii_uppercase if c != old])
                             for old in self.probe)
        return self.probe, self.body("PreToolUse", tool_name="Bash", tool_use_id=self.probe,
                                     tool_input={"command": self.probe})


# ---- the account --------------------------------------------------------------------------------

class Claude:
    """`folder` is its configuration (`CLAUDE_CONFIG_DIR`), `programs` a folder of the PATH of
    volee, and `env` what its sessions are given: it must hold the folder of the run, which proves
    that they are the run's (`ours.py`)."""

    def __init__(self, folder, programs, env, seed=1):
        self.folder, self.env, self.rng = folder, env, random.Random(seed)
        self.agents = []
        self.listing = os.path.join(folder, "listing.json")
        path = os.path.join(programs, "claude")
        with open(path, "w") as file:
            file.write(SCRIPT.format(listing=self.listing, takes=LISTING_TAKES))
        os.chmod(path, 0o755)
        self.list()

    def list(self):
        """What `claude agents --json` answers from now on."""
        with open(self.listing + ".new", "w") as file:
            json.dump([one.listed() for one in self.agents], file)
        os.replace(self.listing + ".new", self.listing)

    def asked(self):
        """How many times its sessions were listed since the start."""
        path = self.listing + ".asked"
        return os.path.getsize(path) if os.path.exists(path) else 0

    def add(self, cwd, name=None):
        """A session that is listed. Its `SessionStart` is still to be posted."""
        agent = Agent(self, len(self.agents), cwd, name)
        self.agents.append(agent)
        self.list()
        return agent

    def leave(self, agent):
        """Its program ends, and Claude Code lists it no more."""
        self.agents.remove(agent)
        self.list()
        agent.end()

    def replace(self, agent):
        """The same work goes on in a new program and a new session."""
        agent.end()
        agent.process = agent.program()
        agent.started = int(time.time() * 1000)
        agent.begin()
        self.list()

    def end(self):
        """Ends every program that stands for a session."""
        for agent in self.agents:
            agent.end()


def post(port, token, event, body, pid=None):
    """Posts one hook to the daemon that listens on `port` and returns its answer, or None when it
    says nothing. `pid` is the program of the session, sent with `SessionStart`."""
    headers = {"Authorization": "Bearer " + token, "Content-Type": "application/json"}
    if pid:
        headers["x-volee-ppid"] = str(pid)
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=30)
    try:
        connection.request("POST", "/hooks/" + event, body, headers)
        answer = connection.getresponse()
        said = answer.read()
    finally:
        connection.close()
    if answer.status >= 300:
        raise RuntimeError("the hook {} was answered {}".format(event, answer.status))
    return json.loads(said) if said else None
