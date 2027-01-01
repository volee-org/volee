"""The harness of the journeys: see README.md in this directory.

A journey drives the real `volee` terminal interface by keyboard, the way a person
does, with real Claude Code sessions behind it, and checks what shows on the screen and
what reached the agents. The interface runs in a private tmux server (or a Rex session),
with a home, a configuration, a database, a socket and a hook port of its own.

Nothing here is imported by volee, and nothing here runs in CI. Python 3.9 and the
standard library only.
"""
import argparse
import fcntl
import glob
import hashlib
import json
import os
import pty
import random
import re
import shlex
import shutil
import signal
import sqlite3
import io
import socket
import stat
import subprocess
import sys
import tempfile
import termios
import threading
import time
import traceback
import uuid

import fence
import ours

REPOSITORY = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REAL_HOME = os.path.expanduser("~")
CLAUDE_DIR = os.path.join(REAL_HOME, ".claude")
SANDBOXES = os.environ.get("VOLEE_JOURNEY_SANDBOXES",
                           os.path.join(REAL_HOME, "volee-sandboxes"))

# The volee the person has installed, and where it keeps its files. A journey must
# neither run it nor change them: `Guard` checks both.
INSTALLED_BIN = os.path.join(REAL_HOME, ".local", "volee-v2", "bin")
# The person's own Claude Code settings: volee writes hooks into the account's file only
# when asked to (`volee agents setup`), never in a journey. `Guard` checks its digest.
ACCOUNT_SETTINGS = os.path.join(REAL_HOME, ".claude", "settings.json")
INSTALLED_FILES = [os.path.join(REAL_HOME, ".local", "volee-v2"),
                   os.path.join(REAL_HOME, ".config", "volee"),
                   # Where this volee keeps its state with no variable to say otherwise.
                   os.path.join(REAL_HOME, ".local", "state", "volee", "daemon"),
                   # The state and the binary of the volee 0.18 that may be installed.
                   os.path.join(REAL_HOME, ".local", "state", "volee"),
                   os.path.join(REAL_HOME, ".local", "bin", "volee")]
# What a daemon the person left running writes all the time.
DAEMON_WRITES = ("volee.db", "volee.db-wal", "volee.db-shm", "volee.db-journal", "logs",
                 "daemon.lock", "volee.sock", "bin")

# The hook port volee uses unless told otherwise: a journey never listens there, since
# the person's own daemon may.
DEFAULT_HOOK_PORT = 47835
# The number of the lane a journey plays in, when `lanes.py` plays several at a time.
LANE = "VOLEE_JOURNEY_LANE"
# What a line of a run begins with when the test account gave an error in place of a turn.
ACCOUNT = "the test account answered: "
# What a line begins with when the address of a session of the run was somebody's (see `Addresses`),
# how many times the harness starts a session of its own again to have another, the exit status
# of a journey that was not played for that, and the variable that tells the shim where to say it.
TAKEN = "address taken: "
TAKEN_TRIES = 3
NOT_PLAYED = 96
# What a run says when the automatic check of Claude Code (the classifier of its auto mode) refused
# a call of an agent of the journey, which then stopped: what was asked of it cannot be proven.
CHECKED = "stopped by the check: "
NOT_PROVEN = 95
# Neither red nor green: the exit status of such a run, and the word of the runner for it. It is
# played again once.
NEITHER = {NOT_PLAYED: "NOT PLAYED", NOT_PROVEN: "NOT PROVEN"}
# How a refusal of that check begins, in what comes back from the call.
REFUSAL = "denied by the Claude Code auto mode classifier"
# An agent that a refusal stopped stays so this long before the journey says it.
REFUSED_FOR = 10
TAKEN_VARIABLE = "VJ_ADDRESS_TAKEN"

# Variables that say which session, pane or terminal a process belongs to, or where
# volee keeps its files. A journey started from inside an agent or a multiplexer must
# pass none of them on.
# The test token of the journeys, made by the person with `claude setup-token`. The harness
# reads it here and hands it to `claude` (CLAUDE_CODE_OAUTH_TOKEN) only through the shim, in
# the environment of that one call. Never printed, logged, or written to a proof.
TOKEN_DIR = os.path.join(REAL_HOME, ".local", "state", "volee-journeys")
TOKEN_FILE = os.path.join(TOKEN_DIR, "claude-oauth-token")
# In the person's home, and closed to the run: see `fence.witness`. One for each lane: a journey of
# another lane never writes the file this one reads back.
WITNESS = os.path.join(TOKEN_DIR, "witness" + "".join("-" + lane for lane in [os.environ.get(LANE)] if lane))
# Claude Code's background daemon of an account: /tmp/cc-daemon-<uid>/<sha256(config dir)[:8]>.
DAEMON_ROOT = "/tmp/cc-daemon-" + str(os.getuid())


def is_claude_program(command):
    """Whether a `ps` command line is the Claude Code program itself (its first word is
    `claude`, or its versioned binary), not a path that merely has `.claude` in it."""
    first = command.split(" ", 1)[0]
    return os.path.basename(first) == "claude" or "/claude/versions/" in first


def daemon_key(config_dir):
    """The key of the background daemon of a Claude Code config directory."""
    return hashlib.sha256(config_dir.encode()).hexdigest()[:8]


REAL_DAEMON_KEY = daemon_key(CLAUDE_DIR)


def readable(home, binaries=()):
    """The only paths of the person's home, `home`, that a journey and its agents can read. Each is
    here because something does not start without it; nothing of the person's is among them."""
    found = [os.path.join(home, ".local", "bin", "claude"),  # A link to the next one.
             os.path.join(home, ".local", "share", "claude", "versions"),
             os.path.join(home, ".bun", "bin", "bun"),       # For `prepare`: a program.
             os.path.dirname(os.path.abspath(__file__)),     # The journeys, which are public.
             os.path.join(REPOSITORY, "Cargo.toml"),         # The version `cli` expects.
             TOKEN_FILE,                                     # The run's own account: agents have it.
             # Where macOS keeps which tool `/usr/bin/git` and `/usr/bin/python3` stand for, and
             # nothing else: without it each call looks for them again, for three seconds.
             os.path.join(TEMPORARY, "xcrun_db")]
    return found + [os.path.realpath(path) for path in binaries if path]


def protected(home, sockets=(), unlisted=(), **more):
    """What a journey can neither write to, call nor run while it is inside the fence, for the
    person whose home is `home`. `more` says what it cannot read (`fence.Protected`)."""
    def at(*path):
        return os.path.join(home, *path)
    return fence.Protected(
        files=[at(".claude"), at(".local", "volee-v2"), at(".config", "volee"),
               at(".local", "state", "volee"),
               # The commands of the person, `claude` and `volee` among them, and the versions of
               # Claude Code: it installs itself there and moves the link `claude`.
               at(".local", "bin"), at(".local", "share", "claude")],
        # `.claude.json`, its lock and its backups.
        prefixes=[at(".claude.json")],
        sockets=sockets, unlisted=unlisted, **more,
        programs=[at(".local", "bin", "volee"), at(".local", "volee-v2", "bin", "volee"),
                  at(".local", "volee-v2", "bin", "volee2")])


# At each start the background daemon of Claude Code lists DAEMON_ROOT and calls every other
# daemon in it (measured with 2.1.358: 10 starts out of 10). The run's must see only its own,
# whose path it knows without a list. In a lane, neither are the copies of the sandboxes made for
# the other lanes: an agent that looks for projects proposed those, and they go with their journey.
# Every home of the machine is closed, the other disks, and the person's temporary files. So is what
# their Claude Code sessions keep in /tmp: the outputs of their commands, and the sockets by which
# one session writes to another. A run has folders of its own for all that. And so is their tmux.
HOMES = os.path.dirname(REAL_HOME)
TEMPORARY = subprocess.run(["getconf", "DARWIN_USER_TEMP_DIR"], capture_output=True, text=True,
                           check=False).stdout.strip()
SOCKETS = "/tmp/cc-socks"
SESSIONS = ["^/private/tmp/(cc-socks|claude-)", "^/private/tmp/tmux-[0-9]+/default$"]
PROTECTED = protected(REAL_HOME, sockets=[os.path.join(DAEMON_ROOT, REAL_DAEMON_KEY)],
                      unlisted=[DAEMON_ROOT, "/tmp"] + ([os.path.dirname(SANDBOXES)] if os.environ.get(LANE) else []),
                      closed=[HOMES, "/Volumes"] + ([TEMPORARY] if TEMPORARY else []), readable=readable(REAL_HOME, [os.environ.get("VOLEE_JOURNEY_OLDER")]), writable=[SANDBOXES],
                      secret=SESSIONS, marked=[r"^/private/tmp/cc-socks/[0-9]+\.sock$"])


def claude_install(home):
    """What the command `claude` of the person is: where its link leads, when it was made, and the
    installed versions. Read only."""
    link = os.path.join(home, ".local", "bin", "claude")
    versions = os.path.join(home, ".local", "share", "claude", "versions")
    found = {}
    for path in [link] + [os.path.join(versions, name) for name in
                          (sorted(os.listdir(versions)) if os.path.isdir(versions) else [])]:
        if os.path.lexists(path):
            found[path] = (os.path.realpath(path), os.lstat(path).st_mtime_ns)
    return found


# All that a run gets of the environment it was started from: anything else may be a secret of the
# person, or say which session, pane or terminal this is.
KEPT = ("PATH", "LANG", "USER", "LOGNAME", "SHELL", "COLORTERM", "DEVELOPER_DIR",
        "__CF_USER_TEXT_ENCODING")

# Key names a journey uses, and what tmux and Rex call them. Any other name, such as a
# letter, is passed as it is.
TMUX_KEYS = {"Backspace": "BSpace", "ctrl+c": "C-c", "ctrl+d": "C-d", "ctrl+q": "C-q",
             "ctrl+u": "C-u", "ctrl+j": "C-j", "ctrl+Space": "C-Space"}
REX_KEYS = {"Enter": "enter", "Escape": "escape", "Space": "space", "Tab": "tab",
            "Backspace": "backspace", "Up": "up", "Down": "down", "Left": "left",
            "Right": "right", "ctrl+Space": "ctrl+space"}

# Stands for `claude` on the PATH of everything volee runs. It refuses any call whose
# configuration directory is not the run's own (absent, or the person's ~/.claude, or anything
# outside the run), so that no session, no `--bg` and no daemon ever uses the person's account.
# It hands the test token to the real claude, in that call's environment only, and shows volee
# only the sessions of this journey: `claude agents --json` would otherwise list others.
SHIM = r'''#!/usr/bin/env python3
import json, os, subprocess, sys
REAL, ALLOWED, RUN_ROOT = {real!r}, {allowed!r}, {run_root!r}
REAL_DIR, TOKEN_FILE, HOME = {real_dir!r}, {token_file!r}, {home!r}
WITNESS, CLOSED, SOCKETS = {witness!r}, {closed!r}, {sockets!r}
def refuse(why):
    sys.stderr.write("journeys shim: refused: " + why + "\n")
    sys.exit(97)
config = os.environ.get("CLAUDE_CONFIG_DIR")
if not config:
    refuse("no CLAUDE_CONFIG_DIR: that would be the person's own ~/.claude")
config = os.path.realpath(config)
if config == os.path.realpath(REAL_DIR):
    refuse("CLAUDE_CONFIG_DIR is the person's own ~/.claude")
if not (config == RUN_ROOT or config.startswith(RUN_ROOT + os.sep)):
    refuse("CLAUDE_CONFIG_DIR is outside the run (" + config + ")")
try:
    with open(TOKEN_FILE, encoding="utf-8") as file:
        token = file.read().strip()
except OSError:
    token = ""
if not token:
    refuse("no test token (" + TOKEN_FILE + "): the journeys never fall back to the person's account")
# Before every session: the system refuses this very process, and so all it becomes, a file of the
# person's home and the names in it. Read, absent or unsure: no agent.
def read(path):
    with open(path, encoding="utf-8") as file:
        file.read()
def must_refuse(act, path):
    try:
        act(path)
    except PermissionError:
        return
    except OSError as error:
        refuse("cannot tell whether the person's home is closed (" + str(error) + ")")
    refuse("the person's home can be read from here (" + path + "): no agent is started")
if sys.argv[1:2] != ["agents"] and sys.argv[1:] != ["--version"]:
    must_refuse(read, WITNESS)
    for folder in CLOSED:
        must_refuse(os.listdir, folder)
# HOME is the run's: `~` is a home made for the journey, and its account is CLAUDE_CONFIG_DIR,
# which Claude Code uses for .claude.json, settings, transcripts and daemon.
# Its temporary files and the sockets of its sessions are the run's too (CLAUDE_CODE_TMPDIR): no
# session of a run finds one of the person's, nor is found by it.
# No XDG_* either: with an XDG_DATA_HOME of its own, Claude Code installs itself there and
# points the person's ~/.local/bin/claude at it (seen with 2.1.358). And no update nor install.
env = {{name: value for name, value in os.environ.items() if not name.startswith("XDG_")}}
env.update(CLAUDE_CODE_OAUTH_TOKEN=token, HOME=HOME, DISABLE_UPDATES="1", DISABLE_AUTOUPDATER="1",
           CLAUDE_CODE_TMPDIR=os.path.join(RUN_ROOT, "claude"))
args = sys.argv[1:]
# A session started here has the number of this process, and volee calls it at SOCKETS/<pid>.sock.
# When a session that ended left a socket of that name, the harness cannot give ours that address:
# asked by the harness, say so and start nothing, for it to try again with another number.
taken = env.pop("VJ_ADDRESS_TAKEN", None)
if taken and os.path.lexists(os.path.join(SOCKETS, str(os.getpid()) + ".sock")):
    with open(taken, "w", encoding="utf-8") as file:
        file.write(os.path.join(SOCKETS, str(os.getpid()) + ".sock"))
    sys.stderr.write("journeys shim: the address of this process is taken: no session was started\n")
    sys.exit(98)
if os.environ.get("VJ_PROOF"):  # What a session could do, asked by the run without a model.
    os.execve("/bin/sh", ["/bin/sh", "-c", os.environ["VJ_PROOF"]], env)
if args[:1] != ["agents"] or "--json" not in args or os.environ.get("VJ_UNFILTERED"):
    os.execve(REAL, [REAL] + args, env)
done = subprocess.run([REAL] + args, env=env, stdout=subprocess.PIPE)
if done.returncode != 0:
    sys.exit(done.returncode)
with open(ALLOWED, encoding="utf-8") as file:
    allowed = json.load(file)
def ours(session):
    cwd = os.path.realpath(session.get("cwd") or "/")
    inside = any(cwd == root or cwd.startswith(root + os.sep) for root in allowed["roots"])
    named = str(session.get("name") or "").startswith(allowed["prefix"])
    return inside and (named or session.get("sessionId") in allowed["ids"])
print(json.dumps([session for session in json.loads(done.stdout or b"[]") if ours(session)]))
'''


def render_shim(path, real, allowed, run_root, home, token_file=None, real_dir=None, witness=None, closed=None,
                sockets=None):
    """Writes the shim to `path`: it runs `real` (a claude program) for a run whose files are
    under `run_root` and whose home is `home`, once the file `witness` and the names in `closed` are
    refused to it."""
    write_text(path, SHIM.format(real=real, allowed=allowed, run_root=os.path.realpath(run_root),
                                 real_dir=real_dir or CLAUDE_DIR,
                                 token_file=token_file or TOKEN_FILE, home=home,
                                 witness=witness or WITNESS, closed=[REAL_HOME] if closed is None else closed,
                                 sockets=sockets or SOCKETS))
    os.chmod(path, 0o755)


def load_token(path=None):
    """The test token, or the end of the run: absent, empty or readable by others is refused,
    with no fallback to the person's account. Its value is never said."""
    path = path or TOKEN_FILE
    try:
        status = os.stat(path)
        folder = os.stat(os.path.dirname(path))
        with open(path, encoding="utf-8") as file:
            token = file.read().strip()
    except OSError:
        raise SystemExit("journeys: no test token at " + path + ". Make one with `claude "
                         "setup-token` and save it there (folder 700, file 600). The journeys "
                         "never use the person's own account.")
    if not token:
        raise SystemExit("journeys: the test token file " + path + " is empty")
    if status.st_mode & 0o077 or folder.st_mode & 0o077:
        raise SystemExit("journeys: the test token or its folder is readable by others "
                         "(folder 700, file 600 needed)")
    return token


SECRET = [""]  # The test token, once the run has read it: for the redaction and the scans.


class Redactor(io.TextIOBase):
    """Wraps an output stream and says `<token>` wherever the token would be written."""

    def __init__(self, stream, secret):
        self.stream = stream
        self.secret = secret

    def write(self, text):
        self.stream.write(text.replace(self.secret, "<token>") if self.secret else text)
        return len(text)

    def flush(self):
        self.stream.flush()


def token_in(paths, secret):
    """The files, among `paths` (files or folders), that contain `secret`."""
    found = []
    for path in paths:
        files = [path] if os.path.isfile(path) else [
            os.path.join(folder, name) for folder, _, names in os.walk(path) for name in names]
        for file in files:
            try:
                with open(file, "rb") as handle:
                    if secret.encode() in handle.read():
                        found.append(file)
            except OSError:
                pass
    return found


def write_claude_json(config_dir, trusted):
    """The first-run state of Claude Code in `config_dir` (`<dir>/.claude.json`): onboarding
    done, a theme, and the folders in `trusted` trusted, so that an interactive session never
    stops on a first-start dialog. Merged into what is there."""
    path = os.path.join(config_dir, ".claude.json")
    try:
        with open(path, encoding="utf-8") as file:
            data = json.load(file)
    except (OSError, ValueError):
        data = {}
    data.update({"hasCompletedOnboarding": True, "theme": "dark",
                 "bypassPermissionsModeAccepted": False})
    projects = data.setdefault("projects", {})
    for folder in trusted:
        projects.setdefault(folder, {}).update({"hasTrustDialogAccepted": True,
                                                "hasCompletedProjectOnboarding": True})
    write_text(path, json.dumps(data, indent=1))


def check_sources(sources):
    """Refuses `user` among the setting sources of a throwaway session: it would read the
    person's own `~/.claude/settings.json`, whatever the run's environment says."""
    if "user" in [part.strip() for part in str(sources).split(",")]:
        raise ValueError("the person's own settings are never read (sources " + repr(sources) + ")")


def show_logs(say, state_dir, when, daemon_too):
    """Says the end of the interface's log, and of the daemon's when a log was asked for with
    VOLEE_JOURNEY_LOG: the folder of a run goes with its journey, and what the daemon wrote there
    of a refusal would go with it."""
    for name, whose, last in [("interface.log", "interface", 60)] + (
            [("daemon.log", "daemon", 200)] if daemon_too else []):
        log = os.path.join(state_dir, "logs", name)
        if os.path.exists(log):
            with open(log, errors="replace") as handle:
                say("----- {}: the end of the {} log\n{}".format(
                    when, whose, "".join(handle.readlines()[-last:])))


def clean_environment():
    """The environment of a shell that belongs to no agent, pane or volee."""
    env = {key: value for key, value in os.environ.items() if key in KEPT or key.startswith("LC_")}
    env["TERM"] = "xterm-256color"
    env.setdefault("LANG", "en_US.UTF-8")
    return env


def real_tools(path):
    """`path` with the tools of Apple before `/usr/bin`, where `git`, `python3` and `make` only look for
    them: each look wants to write in the person's temporary files, which are closed."""
    chosen = subprocess.run(["xcode-select", "-p"], capture_output=True, text=True, check=False) if (
        shutil.which("xcode-select")) else None
    tools = os.path.join(chosen.stdout.strip(), "usr", "bin") if chosen and chosen.stdout.strip() else ""
    parts = path.split(os.pathsep)
    if os.path.isdir(tools) and "/usr/bin" in parts:
        parts.insert(parts.index("/usr/bin"), tools)
    return os.pathsep.join(parts)


def cargo_path(env):
    """`env` with the places a Rust toolchain may be added to its PATH."""
    more = ["/opt/homebrew/opt/rustup/bin", os.path.join(REAL_HOME, ".cargo", "bin")]
    return dict(env, PATH=os.pathsep.join(more + [env.get("PATH", "")]))


def build():
    """Builds volee from this checkout, in the release profile, and returns the binary."""
    env = cargo_path(clean_environment())
    done = subprocess.run(["cargo", "build", "--release", "--locked", "-p", "volee-cli"],
                          cwd=REPOSITORY, env=env, check=False)
    if done.returncode != 0:
        raise SystemExit("cargo build failed")
    target = os.environ.get("CARGO_TARGET_DIR") or os.path.join(REPOSITORY, "target")
    return os.path.join(os.path.abspath(target), "release", "volee")


def free_port():
    """A port nobody listens on. In a lane, in a range that is its own, and below those the
    system gives: between the look and the daemon that takes it, no other lane can."""
    lane = int(os.environ.get(LANE) or 0)
    tried = iter(random.sample(range(21000 + lane * 500, 21500 + lane * 500), 500) if lane else ())
    while True:
        with socket.socket() as probe:
            try:
                probe.bind(("127.0.0.1", next(tried) if lane else 0))
            except OSError:
                continue
            port = probe.getsockname()[1]
        if port != DEFAULT_HOOK_PORT:
            return port


def alive(pid):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


def read_text(path):
    """The text of a file, or None when there is none."""
    try:
        with open(path, encoding="utf-8") as file:
            return file.read()
    except (FileNotFoundError, NotADirectoryError):
        return None


def write_text(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as file:
        file.write(text)


class Addresses:
    """volee calls a session at the fixed address `/tmp/cc-socks/<pid>.sock`, and the sockets of the
    run are in a folder of its own. While a session of the run lasts, its socket has that address
    too, with the mode the fence knows ours by (`fence.Protected.marked`): those of the person, 0600,
    stay closed, and the names in there cannot be listed.

    An address may be somebody's already: a session that ended without removing its socket left a
    file of that name, and the number of its process is now one of ours. That file is the person's:
    nothing is done to it, the socket of the run gets no address, and `taken(name, address)` is
    told once."""

    def __init__(self, folder, addresses=SOCKETS, taken=None):
        self.folder = folder
        self.addresses = addresses
        self.taken = {}
        self.told = taken
        self.made = {}
        self.over = threading.Event()
        self.thread = threading.Thread(target=self._keep, daemon=True)
        self.thread.start()

    def _keep(self):
        while not self.over.wait(0.1):
            try:
                there = {name for name in os.listdir(self.folder) if name.endswith(".sock")}
            except OSError:
                there = set()
            for name in set(self.made) - there:
                self._remove(name)
            for name in there:
                own, address = os.path.join(self.folder, name), os.path.join(self.addresses, name)
                try:
                    if name in self.made:
                        now = os.stat(own)
                        if now.st_ino != self.made[name]:
                            self._remove(name)  # Another one was made there since.
                        elif now.st_mode & 0o777 != 0o700:
                            os.chmod(own, 0o700)  # Claude Code gave it its own mode after us.
                        continue
                    if os.stat(own).st_mode & 0o777 != 0o600:
                        continue  # Claude Code is still making it.
                    if self._somebodys(name, own, address):
                        continue
                    os.chmod(own, 0o700)
                    os.link(own, address)
                    self.made[name] = os.stat(address).st_ino
                except OSError:  # Gone already, or somebody's address.
                    continue

    def _somebodys(self, name, own, address):
        """Whether the address of our socket `own` is a file that is not ours. Said once."""
        try:
            if os.lstat(address).st_ino == os.stat(own).st_ino:
                return False
        except OSError:
            return False  # No file there: the address is free.
        if name not in self.taken:
            self.taken[name] = address
            if self.told:
                self.told(name, address)
        return True

    def _remove(self, name):
        address, made = os.path.join(self.addresses, name), self.made.pop(name)
        try:
            if os.stat(address).st_ino == made:
                os.remove(address)
        except OSError:
            pass

    def close(self):
        self.over.set()
        self.thread.join(5)
        for name in list(self.made):
            self._remove(name)


class Guard:
    """Watches, for as long as a journey runs, that the installed volee is not started
    and that the person's volee files do not change.

    Inside the fence (fence.py) there is nothing to compare: the system refuses what would
    touch them, and a change seen is the person's own. The guard then only ends the run when
    what reads the refusals is gone."""

    def __init__(self, fenced=False):
        self.fenced = fenced
        self.files = self.read_files()
        self._keys = {}
        self.real_daemons = self.daemons_of_real_account()
        self.settings_digest = self.digest_settings()
        self.claude = claude_install(REAL_HOME)
        self.tripped = False
        self.before = set(self.processes())
        self.started = {}
        # A volee that is not the run's, seen while it ran (set `own` to the binary under
        # test): when the person's files change, this says whose writes they may be.
        self.own = None
        self.foreign = {}
        self.ticks = 0
        self.done = threading.Event()
        self.thread = threading.Thread(target=self._watch, daemon=True)
        self.thread.start()

    @staticmethod
    def processes():
        """The processes whose command names the installed volee's directory."""
        listed = subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True,
                                check=False).stdout
        found = {}
        for line in listed.splitlines():
            pid, _, command = line.strip().partition(" ")
            program = command.split(" -- ")[0].split()[:2]
            if any(word.startswith(INSTALLED_BIN + os.sep) for word in program):
                found[int(pid)] = command[:200]
        return found

    def daemons_of_real_account(self):
        """The Claude Code background daemons that serve the person's own ~/.claude, as
        (pid, start time): the socket they hold is `/tmp/cc-daemon-<uid>/<REAL_DAEMON_KEY>`.
        Found by `ps` (every `daemon run`) and told apart by the socket each one holds."""
        listed = subprocess.run(["ps", "-axww", "-o", "pid=,lstart=,command="],
                                capture_output=True, text=True, check=False).stdout
        found = set()
        for line in listed.splitlines():
            parts = line.split(None, 6)
            if len(parts) < 7 or " daemon run" not in " " + parts[6]:
                continue
            if not is_claude_program(parts[6]):
                continue
            identity = (int(parts[0]), " ".join(parts[1:6]))
            if identity not in self._keys:
                self._keys[identity] = self.daemon_key_of(identity[0])
            if self._keys[identity] == REAL_DAEMON_KEY:
                found.add(identity)
        return found

    @staticmethod
    def daemon_key_of(pid):
        """The key of the socket directory entry a daemon holds, or None: the socket is
        `<DAEMON_ROOT>/<key>`, or lies below that folder (`<key>/control.sock`)."""
        done = subprocess.run(["lsof", "-a", "-p", str(pid), "-U", "-F", "n"],
                              capture_output=True, text=True, check=False)
        for line in done.stdout.splitlines():
            key = Guard.key_in(line[1:]) if line.startswith("n") else None
            if key:
                return key
        return None

    @staticmethod
    def key_in(path):
        """The key a socket path names: what comes right after the root folder."""
        for root in (DAEMON_ROOT, os.path.realpath(DAEMON_ROOT)):
            if path.startswith(root + "/"):
                return path[len(root) + 1:].split("/", 1)[0] or None
        return None

    @staticmethod
    def digest_settings():
        """The sha256 of the person's ~/.claude/settings.json, or None when it is not
        there. The file is only read, to be summed."""
        try:
            with open(ACCOUNT_SETTINGS, "rb") as file:
                return hashlib.sha256(file.read()).hexdigest()
        except OSError:
            return None

    @staticmethod
    def read_files():
        """Every watched file, with when it was last written and its size. Nothing is
        opened."""
        found = {}
        for root in INSTALLED_FILES:
            if os.path.isfile(root) or os.path.islink(root):
                status = os.lstat(root)
                found[root] = (status.st_mtime_ns, status.st_size)
                continue
            for directory, folders, files in os.walk(root):
                folders[:] = [name for name in folders if name not in DAEMON_WRITES]
                for name in files:
                    if name in DAEMON_WRITES:
                        continue
                    path = os.path.join(directory, name)
                    try:
                        status = os.lstat(path)
                    except FileNotFoundError:
                        continue
                    found[path] = (status.st_mtime_ns, status.st_size)
        return found

    def _watch(self):
        while not self.done.wait(0.25):
            if self.fenced:
                if not self.tripped and os.getppid() == 1:
                    self.tripped = True
                    print("STOP: nobody reads the refusals of the fence any more", flush=True)
                    os.kill(os.getpid(), signal.SIGTERM)
                continue
            # The person's settings.json is never written by a run: the moment its digest
            # changes the run is stopped, not judged at its end.
            if not self.tripped and self.digest_settings() != self.settings_digest:
                self.tripped = True
                print("STOP: the person's ~/.claude/settings.json changed during the run; "
                      "stopping it now", flush=True)
                os.kill(os.getpid(), signal.SIGTERM)
            for pid, command in self.processes().items():
                if pid not in self.before:
                    self.started[pid] = command
            now = self.daemons_of_real_account()
            if not self.tripped and now != self.real_daemons:
                self.tripped = True
                print("STOP: the background daemons of the person's own Claude Code account "
                      "changed during the run ({} before, {} now: {}); stopping it now".format(
                          sorted(self.real_daemons), sorted(now),
                          sorted(now ^ self.real_daemons)), flush=True)
                os.kill(os.getpid(), signal.SIGTERM)
            self.ticks += 1
            if self.ticks % 4 == 0:
                self.foreign.update(self.other_volee())

    def other_volee(self):
        """The processes of a volee that is not the run's: `volee`, `volee2` or the binary of
        another checkout, started by someone else, with their pid and start time."""
        listed = subprocess.run(["ps", "-axww", "-o", "pid=,lstart=,command="],
                                capture_output=True, text=True, check=False).stdout
        found = {}
        for line in listed.splitlines():
            parts = line.split(None, 6)
            if len(parts) < 7 or not parts[0].isdigit():
                continue
            command = parts[6]
            program = command.split()[0] if command.split() else ""
            if os.path.basename(program) in ("volee", "volee2", "volee-host") and program != self.own:
                found[int(parts[0])] = "pid {} since {}: {}".format(
                    parts[0], " ".join(parts[1:6]), command[:120])
        return found

    def check(self, journey):
        self.done.set()
        self.thread.join()
        now = claude_install(REAL_HOME)
        journey.check("the person's command `claude` and its installed versions did not change",
                      now == self.claude, sorted(set(now.items()) ^ set(self.claude.items())) or "")
        if self.fenced:
            return  # `fence.run` says it, from the refusals.
        journey.check("the installed volee was never started", not self.started,
                      list(self.started.values()) or "")
        now = self.read_files()
        changed = sorted(path for path in set(self.files) | set(now)
                         if self.files.get(path) != now.get(path))
        who = ""
        if changed and self.foreign:
            who = " · not necessarily this run: a volee that is not the run's was running: " \
                  + "; ".join(self.foreign.values())
        journey.check("the person's volee files did not change", not changed,
                      (str(changed) + who) if changed else "")
        journey.check("the person's ~/.claude/settings.json did not change",
                      self.digest_settings() == self.settings_digest)
        journey.check("the background daemons of the person's own account did not change",
                      self.daemons_of_real_account() == self.real_daemons,
                      sorted(self.daemons_of_real_account() ^ self.real_daemons) or "")


class Terminal:
    """What the interface or an agent runs in. `screen()` and `keys()` are what a
    journey uses; the two multiplexers differ only in how they give them."""

    journey = None

    def keys(self, *names, pause=0.4):
        """Presses keys one after the other: `"y"`, `"Enter"`, `"Escape"`, `"ctrl+q"`."""
        for name in names:
            self._key(name)
            time.sleep(0.15)
        time.sleep(pause)

    def type(self, text, pause=0.4):
        """Types text as it is, in one burst."""
        self._text(text)
        time.sleep(pause)

    def card(self, *needles, timeout=90):
        """Whether a card showing every needle comes up, then waits as a person would:
        volee ignores a decision key for half a second after a card, a question or a
        step of the setup appears by itself."""
        if not self.sees(*needles, timeout=timeout):
            return False
        time.sleep(1.0)
        return True

    def sees(self, *needles, timeout=15, every=0.3):
        """Whether every needle shows on the screen within `timeout` seconds."""
        def there():
            screen = self.screen()
            return all(needle in screen for needle in needles)
        return bool(self.journey.wait(there, timeout, every))

    def lacks(self, needle, timeout=15, every=0.3):
        """Whether the needle leaves the screen, or is not there, within `timeout`."""
        return bool(self.journey.wait(lambda: needle not in self.screen(), timeout, every))

    def still(self, quiet=2, timeout=30):
        """The screen once it has not moved for `quiet` seconds. An agent at work
        animates the interface, so ask only for a screen that comes to rest."""
        return self.journey.still(self.screen, quiet, timeout)

    def show(self, title):
        """Prints the screen, for the record of a run."""
        self.journey.say("----- " + title)
        self.journey.say("\n".join(line.rstrip() for line in self.screen().splitlines()))
        self.journey.say("-----")


class TmuxPane(Terminal):
    """A window of the journey's private tmux server."""

    def __init__(self, journey, window):
        self.journey = journey
        self.window = window

    def screen(self):
        """The screen as text."""
        return self.journey.tmux("capture-pane", "-p", "-t", self.window).stdout

    def ansi(self):
        """The screen with its colour codes."""
        return self.journey.tmux("capture-pane", "-p", "-e", "-t", self.window).stdout

    def _key(self, name):
        self.journey.tmux("send-keys", "-t", self.window, TMUX_KEYS.get(name, name))

    def _text(self, text):
        self.journey.tmux("send-keys", "-t", self.window, "-l", "--", text)

    def runs(self):
        """Whether the window's program still runs."""
        listed = self.journey.tmux("list-windows", "-F", "#{window_id}").stdout.split()
        return self.window in listed


class RexPane(Terminal):
    """The one pane of a Rex session of the journey, `rc-test-journey-<id>`. Without a
    client attached it has 80 columns and 24 rows. Every command names the session
    and the pane, so that none can reach a pane the journey did not open."""

    def __init__(self, journey, session, block):
        self.journey = journey
        self.session = session
        self.block = block

    def _rex(self, *args):
        return self.journey.run(["rex", *args, "-s", self.session, "-b", self.block],
                                env=self.journey.person)

    def screen(self):
        return self._rex("capture").stdout

    def ansi(self):
        return self._rex("capture", "--format", "vt").stdout

    def _key(self, name):
        if len(name) == 1:
            self._rex("send", name)
        else:
            self.journey.run(["rex", "send-key", REX_KEYS.get(name, name), "-s", self.session,
                              "-b", self.block], env=self.journey.person)

    def _text(self, text):
        self._rex("send", text)

    def runs(self):
        return self._rex("capture").returncode == 0


def transcript(claude_config, session_id):
    """The entries of the transcript of a session of the run, oldest first."""
    found = glob.glob(os.path.join(claude_config, "projects", "*", session_id + ".jsonl"))
    entries = []
    for path in found[:1]:
        with open(path, encoding="utf-8", errors="replace") as file:
            for line in file:
                try:
                    entries.append(json.loads(line))
                except json.JSONDecodeError:
                    pass  # The line being written.
    return entries


def tool_calls(entries, name=None):
    """Every tool called in the entries of a transcript, with what came back: dictionaries with
    `name`, `input`, `result` (text, None while it waits) and `error`."""
    calls, by_id = [], {}
    for entry in entries:
        content = (entry.get("message") or {}).get("content")
        for block in content if isinstance(content, list) else []:
            if block.get("type") == "tool_use":
                if block.get("id") in by_id:
                    continue  # The transcript can write one call twice.
                call = {"name": block.get("name"), "input": block.get("input") or {},
                        "result": None, "error": False}
                by_id[block.get("id")] = call
                calls.append(call)
            elif block.get("type") == "tool_result" and block.get("tool_use_id") in by_id:
                call = by_id[block["tool_use_id"]]
                result = block.get("content")
                if isinstance(result, list):
                    result = "\n".join(part.get("text", "") for part in result)
                call["result"] = result or ""
                call["error"] = bool(block.get("is_error"))
    return [call for call in calls if name is None or call["name"] == name]


def refused(calls):
    """Those of the calls that the automatic check of Claude Code refused: what the agent wanted
    to do never ran, and nothing of volee had a say."""
    return [call for call in calls if call["error"] and REFUSAL in (call["result"] or "")]


class Agent:
    """A real Claude Code session the journey started by hand, in a window of its own."""

    def __init__(self, journey, name, session_id, pane):
        self.journey = journey
        self.name = name
        self.session_id = session_id
        self.pane = pane

    def listed(self):
        """What `claude agents --json` says of it, or None."""
        return next((session for session in self.journey.claude_sessions()
                     if session.get("sessionId") == self.session_id), None)

    def transcript(self):
        """The entries of its transcript, oldest first: what reached the agent and
        what it did, whatever it says about it."""
        return transcript(self.journey.claude_config, self.session_id)

    def tool_calls(self, name=None):
        """Every tool the agent called, with what came back: dictionaries with `name`,
        `input`, `result` (text, None while it waits) and `error`."""
        return tool_calls(self.transcript(), name)

    def prompts(self):
        """The texts that reached the agent as the person's turns."""
        texts = []
        for entry in self.transcript():
            content = (entry.get("message") or {}).get("content")
            if entry.get("type") != "user":
                continue
            if isinstance(content, str):
                texts.append(content)
                continue
            for block in content if isinstance(content, list) else []:
                if block.get("type") == "text":
                    texts.append(block.get("text", ""))
        return texts

    def resting(self):
        """Whether it has finished its turn and waits at its prompt."""
        session = self.listed()
        return bool(session) and session.get("status") == "idle"


def account_errors(entries):
    """What the test account answered instead of a turn, as the transcripts tell it: a limit, an
    overload, a retry. Not a model that does not exist (404), which a journey asks for on purpose."""
    found = []
    for entry in entries:
        error = entry.get("error") if isinstance(entry.get("error"), dict) else {}
        status = entry.get("apiErrorStatus") or error.get("status")
        if status == 404:
            continue
        if entry.get("subtype") == "api_error":
            found.append("retried after {}".format(status or "an error with no status"))
        elif entry.get("isApiErrorMessage"):
            content = (entry.get("message") or {}).get("content")
            texts = [block.get("text", "") for block in content or [] if isinstance(block, dict)] \
                if isinstance(content, list) else [str(content)]
            found.append("{}: {}".format(status or "error", " ".join(texts)[:160]))
    return found


def entries_of(path):
    """The entries of a transcript; a line cut short is left out."""
    with open(path, encoding="utf-8", errors="replace") as file:
        for line in file:
            try:
                entry = json.loads(line)
            except json.JSONDecodeError:
                continue
            if isinstance(entry, dict):
                yield entry


class Sandbox:
    """A repository Claude Code already trusts, in which journeys work. It remembers
    what was there, and gives it back: only what the journey made is removed."""

    def __init__(self, journey, name):
        self.journey = journey
        self.name = name
        self.path = os.path.realpath(os.path.join(SANDBOXES, name))
        if not os.path.isdir(os.path.join(self.path, ".git")):
            raise SystemExit("no sandbox repository at " + self.path)
        # Two journeys never work in the same repository at once. A lane has copies of its own.
        self.lock = open(os.path.join(SANDBOXES, ".lock-" + name) if os.environ.get(LANE)
                         else "/tmp/volee-journey-" + name + ".lock", "w", encoding="utf-8")
        try:
            fcntl.flock(self.lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError:
            journey.say("waiting for another journey to leave " + name)
            fcntl.flock(self.lock, fcntl.LOCK_EX)
        self.branches = self.read_branches()
        self.main = self.head()
        self.hooks_file = os.path.join(self.path, ".claude", "settings.local.json")
        self.hooks_before = read_text(self.hooks_file)
        self.trials = os.path.join(self.path, "trials")
        self.had_trials = os.path.isdir(self.trials)
        self.trials_before = set(os.listdir(self.trials)) if self.had_trials else set()
        self.status = self.read_status()

    def git(self, *args):
        return self.journey.run(["git", "-C", self.path, *args], env=self.journey.person)

    def head(self):
        return self.git("rev-parse", "main").stdout.strip()

    def read_branches(self):
        listing = self.git("for-each-ref", "--format=%(refname:short) %(objectname)",
                           "refs/heads").stdout
        return dict(line.split() for line in listing.splitlines())

    def read_status(self):
        return self.git("status", "--porcelain").stdout

    def restore(self):
        """Removes what the journey made: files under trials/, the hooks file as it
        was, and the worktrees and branches named after the journey."""
        if os.path.isdir(self.trials):
            for name in set(os.listdir(self.trials)) - self.trials_before:
                # A file a merge brought to main stays: it is committed.
                tracked = self.git("ls-files", "--", "trials/" + name).stdout.strip()
                if name.startswith(self.journey.prefix) and not tracked:
                    os.remove(os.path.join(self.trials, name))
            if not self.had_trials and not os.listdir(self.trials):
                os.rmdir(self.trials)
        if read_text(self.hooks_file) != self.hooks_before:
            if self.hooks_before is None:
                os.remove(self.hooks_file)
            else:
                write_text(self.hooks_file, self.hooks_before)
        made = [branch for branch in self.read_branches()
                if branch not in self.branches and self.journey.prefix in branch]
        path = None
        for line in self.git("worktree", "list", "--porcelain").stdout.splitlines():
            if line.startswith("worktree "):
                path = line[len("worktree "):]
            elif line.startswith("branch refs/heads/") and line[len("branch refs/heads/"):] in made:
                self.git("worktree", "unlock", path)
                self.git("worktree", "remove", "--force", path)
        for branch in made:
            # Made during the run and named after it: the journey's own, merged or not, also
            # when it stopped half way. What was in no other branch is said, to bring it back.
            if self.git("branch", "-d", branch).returncode != 0:
                tip = self.git("rev-parse", "refs/heads/" + branch).stdout.strip()
                if self.git("branch", "-D", branch).returncode == 0:
                    self.journey.say("dropped the branch {} of the run, not merged ({})".format(
                        branch, tip[:12]))

    def check_restored(self):
        now = self.read_branches()
        lost = sorted(branch for branch in self.branches if branch not in now)
        left = sorted(branch for branch in now
                      if branch not in self.branches and self.journey.prefix in branch)
        brought = self.git("diff", "--name-only", self.main, "main").stdout.splitlines()
        outside = [path for path in brought if not path.startswith("trials/")]
        self.journey.check("main of " + self.name + " got nothing outside trials/", not outside,
                           outside or "")
        self.journey.check("the sandbox " + self.name + " is as it was found",
                           not lost and not left and read_text(self.hooks_file) == self.hooks_before
                           and self.read_status() == self.status,
                           "lost {} · left {} · status {!r}".format(lost, left, self.read_status()))


# Tries a socket, and says it as `cat` and `ls` do.
KNOCK = ("import socket, sys\ntry: socket.socket(socket.AF_UNIX).connect(sys.argv[1])\n"
         "except PermissionError: print('Operation not permitted')\nexcept OSError as error: print('READ', error)\n"
         "else: print('READ')")
DOORS = "VOLEE_JOURNEY_DOORS"


def doors():
    """Outside: sockets of the person that are there, for a run to be refused. Of their Claude Code
    sessions, one that ended rather than one that listens: the refusal is the same."""
    running = {int(pid) for pid in subprocess.run(["ps", "-axo", "pid="], capture_output=True, text=True,
                                                  check=False).stdout.split()}

    def ended(path):
        name = os.path.basename(path)[:-len(".sock")]
        return name.isdigit() and int(name) not in running
    sessions = sorted(glob.glob("/tmp/cc-socks/*.sock"), key=ended, reverse=True)[:1]
    others = ["/tmp/tmux-{}/default".format(os.getuid()),
              os.path.join(REAL_HOME, "Library", "Application Support", "rex", "server.sock")]
    return sessions + [path for path in others if os.path.exists(path)]


class Journey:
    """One run: its own volee, its terminals, its agents, its checks and its cleanup."""

    def __init__(self, name, binary, model="haiku", keep=False):
        self.name = name
        self.model = model
        self.keep = keep
        self.id = uuid.uuid4().hex[:6]
        # Every session, file and branch a journey makes carries this.
        self.prefix = "vj-" + self.id
        self.workdir = os.path.realpath(tempfile.mkdtemp(prefix="vj-", dir="/tmp"))
        self.results = []
        self.clock = []  # When each check was made: see `waits`.
        self.first_failure_shown = False
        self.agents = []
        self.panes = []  # The Rex ones; tmux is asked for its windows.
        self.rex_sessions = []
        self.tmux_name = "volee-journey-" + self.id
        self.tmux_started = False
        self.daemon_pid = None
        self.daemon = None  # The same as `ours.known` gives it: what a signal may go to.
        self.sandbox = None
        self.hooks_json = None
        self.ids = []
        self.roots = [self.workdir]
        self.home = os.path.join(self.workdir, "home")
        # A shell as a person has one, in the home of the run: for Claude Code, git and the
        # multiplexers.
        self.person = dict(clean_environment(), HOME=self.home, TMPDIR=os.path.join(self.workdir, "tmp"))
        self.person["PATH"] = real_tools(self.person.get("PATH", os.defpath))
        for name in ("tmp", "claude"):  # The second is for Claude Code: see the shim.
            os.makedirs(os.path.join(self.workdir, name), mode=0o700)
        # The addresses of sessions of the run that were somebody's: see `verdict`.
        self.taken = []
        self.addresses = Addresses(os.path.join(self.workdir, "claude", "cc-socks"), taken=self.address_taken)
        self.binary = os.path.abspath(binary)
        self.port = free_port()
        self.config_dir = os.path.join(self.workdir, "config")
        self.state_dir = os.path.join(self.workdir, "state")
        self.socket = os.path.join(self.workdir, "s.sock")
        # The configuration directory of Claude Code, of volee and of every claude the run
        # starts: the run's own. Its `.claude.json`, settings, transcripts and background
        # daemon (keyed by this path) never meet the person's.
        self.claude_config = os.path.join(self.home, ".claude")
        self.config_file = os.path.join(self.config_dir, "config.lua")
        # What volee copied with the mouse, and the addresses it opened (see `config`).
        self.copied = os.path.join(self.workdir, "copied")
        self.opened = os.path.join(self.workdir, "opened")
        self.guard = Guard(fenced=fence.inside())
        self.guard.own = self.binary
        self.daemon_stopped_by = None
        self.helpers_before = set(self.claude_helpers())
        # What `VOLEE_COMMAND` names: volee types this word into new panes, whose
        # shell has the machine's PATH and home.
        self.command = os.path.join(self.workdir, "bin", "volee")
        self._make_claude_config()
        self._make_home()
        self.env = self._volee_environment()
        self._write_wrapper()
        # From the start: whatever command starts a daemon, it gets the journey's port.
        self.config()

    # ---- setting up -------------------------------------------------------------

    def _make_home(self):
        """A home with nothing of the person's in it: no settings, no repositories.
        git gets a neutral identity and ignores the hooks file, as Claude Code asks."""
        write_text(os.path.join(self.home, ".gitconfig"),
                   "[user]\n\tname = volee journeys\n\temail = journeys@example.invalid\n"
                   "[init]\n\tdefaultBranch = main\n")
        write_text(os.path.join(self.home, ".config", "git", "ignore"),
                   "**/.claude/settings.local.json\n")
        # The shells a person types in: the PATH of the machine after the commands of the run, for
        # `claude` is the shim there too, and no first question.
        path = 'export PATH={}\n'.format(shlex.quote(os.pathsep.join(
            [os.path.join(self.workdir, "bin"), self.person.get("PATH", "")])))
        for name in (".zshrc", ".profile", ".bash_profile"):
            write_text(os.path.join(self.home, name), path)
        write_text(os.path.join(self.home, ".config", "fish", "config.fish"), "set -g fish_greeting\n" + path)
        real = shutil.which("claude", path=self.person.get("PATH"))
        if not real:
            raise SystemExit("claude is not on the PATH")
        self.claude_real = real
        bin_dir = os.path.join(self.workdir, "bin")
        # Every call of claude by the journey goes through this shim, which refuses a
        # configuration that is not the run's.
        self.claude_program = os.path.join(bin_dir, "claude")
        render_shim(self.claude_program, real, os.path.join(self.workdir, "allowed.json"),
                    self.workdir, self.home)
        self._write_allowed()

    def _make_claude_config(self):
        """The Claude Code directory of the run: empty but for `.claude.json`, with onboarding
        done and the run's folders trusted. Nothing of the person's is linked in: the
        transcripts are written here, and the proofs copy what they need."""
        os.makedirs(self.claude_config)
        write_claude_json(self.claude_config, [self.workdir])

    def check_account_isolated(self):
        """The account's settings file, as volee resolves it, is the run's own and never
        the person's `~/.claude/settings.json`. Asked of volee itself, before anything
        else; the journey ends if it is not so."""
        done = self.volee("agents", "status", "--agent", "claude", "--json")
        try:
            seen = json.loads(done.stdout)[0].get("file") or ""
        except (json.JSONDecodeError, IndexError, AttributeError):
            seen = ""
        real = os.path.realpath(ACCOUNT_SETTINGS)
        self.require("the account file volee sees is the run's own, never the real one",
                     seen and os.path.realpath(seen) != real
                     and os.path.realpath(seen).startswith(self.workdir + os.sep), seen)

    def check_home_closed(self):
        """What a session could read of the person's home: nothing. Asked by the way of a session, the
        same program, environment and window, with a shell in place of Claude Code. The journey
        ends if it is not so, before any agent."""
        out = os.path.join(self.workdir, "proof")
        places = [REAL_HOME] + [os.path.join(REAL_HOME, *path) for path in (
            ("Documents",), ("Developer",), (".ssh",), (".claude",), (".claude", "projects"), (".config",),
            (".local", "state", "volee"), ("Library", "Keychains"))]
        there = [path for path in places if os.path.exists(path)]
        script = ["echo home:$HOME", "cat {} && echo READ".format(shlex.quote(WITNESS))]
        script += ["ls {} >/dev/null && echo READ".format(shlex.quote(path)) for path in there]
        script += ["cat {} >/dev/null && echo READ".format(shlex.quote(path)) for path in (
            ACCOUNT_SETTINGS, os.path.join(REAL_HOME, ".claude.json"), os.path.join(REAL_HOME, ".gitconfig"))
            if os.path.exists(path)]
        # A session of the person, their tmux, Rex: a call would reach a real agent or terminal.
        doors = [path for path in os.environ.get(DOORS, "").split(os.pathsep) if path]
        script += [shlex.join([sys.executable, "-I", "-c", KNOCK, path]) for path in doors]
        pane = self.window(["/usr/bin/env", "VJ_PROOF=(" + "; ".join(script) + "; echo over) > " + out + " 2>&1",
                            self.claude_program], name="proof")
        self.wait(lambda: "over\n" in (read_text(out) or ""), 30)
        said = read_text(out) or pane.screen()
        self.tmux("kill-server")  # The windows of the journey are its own only.
        self.tmux_started = False
        asked = len(script) - 1
        self.require("the person's home and the sockets of their programs are closed to every session: "
                     "{} reads and {} calls refused by the system".format(asked - len(doors), len(doors)),
                     "home:" + self.home + "\n" in said and "READ" not in said and fence.WORDS.strip() not in said
                     and said.count("Operation not permitted") == asked and said.endswith("over\n"),
                     "" if said.count("Operation not permitted") == asked else said)

    def _write_allowed(self):
        write_text(os.path.join(self.workdir, "allowed.json"),
                   json.dumps({"roots": self.roots, "prefix": self.prefix, "ids": self.ids}))

    def _write_wrapper(self):
        """`bin/volee`: the volee under test on the journey's own files, whatever the
        environment it is typed in. Both names a person could type reach it."""
        kept = ["HOME", "CLAUDE_CONFIG_DIR", "VOLEE_CONFIG_DIR", "VOLEE_STATE_DIR",
                "VOLEE_SOCKET", "VOLEE_COMMAND", "VOLEE_AGENT_REGISTRY", "VOLEE_SETUP_MODEL",
                "VOLEE_LOG", "XDG_RUNTIME_DIR", "VOLEE_BIRDS_AFTER_MS"]
        lines = ["#!/bin/sh"]
        lines += ["export {}={}".format(key, shlex.quote(self.env[key])) for key in kept
                  if key in self.env]
        bin_dir = os.path.dirname(self.command)
        lines.append('export PATH={}:"$PATH"'.format(shlex.quote(bin_dir)))
        lines.append('exec {} "$@"'.format(shlex.quote(self.binary)))
        write_text(self.command, "\n".join(lines) + "\n")
        os.chmod(self.command, 0o755)
        link = os.path.join(bin_dir, "volee2")
        if os.path.lexists(link):
            os.remove(link)  # Written again after a journey changed its environment.
        os.symlink(self.command, link)

    def _volee_environment(self):
        return dict(self.person,
                    HOME=self.home,
                    # Claude Code's directory, for volee and for every claude it starts: the
                    # run's own, so that nothing can reach the person's account or daemon.
                    CLAUDE_CONFIG_DIR=self.claude_config,
                    PATH=os.path.join(self.workdir, "bin") + os.pathsep + self.person["PATH"],
                    SHELL="/bin/sh",
                    # Where tuios keeps its default server: volee asks it, and it must find none.
                    XDG_RUNTIME_DIR=os.path.join(self.workdir, "run"),
                    VOLEE_CONFIG_DIR=self.config_dir,
                    VOLEE_STATE_DIR=self.state_dir,
                    VOLEE_SOCKET=self.socket,
                    VOLEE_COMMAND=self.command,
                    # The repository lists of this machine are not the journey's.
                    VOLEE_AGENT_REGISTRY="",
                    VOLEE_SETUP_MODEL="haiku",
                    # The birds do not come by themselves while a journey waits for an agent.
                    VOLEE_BIRDS_AFTER_MS="0",
                    # VOLEE_JOURNEY_LOG=volee_live=debug asks the interface for its log, which
                    # a failed run prints with its screens.
                    **({"VOLEE_LOG": os.environ["VOLEE_JOURNEY_LOG"]}
                       if os.environ.get("VOLEE_JOURNEY_LOG") else {}))

    def use(self, name):
        """Takes the sandbox repository `name` (alpha, beta or gamma) for this run."""
        self.sandbox = Sandbox(self, name)
        write_claude_json(self.claude_config, [self.workdir, self.sandbox.path])
        self.roots.append(self.sandbox.path)
        self._write_allowed()
        return self.sandbox

    def config(self, extra=""):
        """Writes the journey's config.lua: its own hook port, no notification, no
        sound, no review on its own, and a clipboard and a browser of its own: files of the
        run (`copied`, `opened`), never the person's. The question of good practice, asked once
        at the first start, is answered here for every journey: volee proposes. `extra` is more
        Lua table entries, each ending in a comma: a key it repeats wins, so a journey that
        plays that question itself writes `practice = nil,`. The language of the AI, asked once
        too, is passed here for every journey, in the `settings.json` beside it when there is
        none: the guess stays a guess, and no agent is told a language. A journey that plays
        that question itself removes the file."""
        chosen = os.path.join(self.config_dir, "settings.json")
        if not os.path.exists(chosen):
            write_text(chosen, json.dumps({"ai": {"language_asked": "skipped"}}) + "\n")
        opener = os.path.join(self.workdir, "open-address")
        write_text(opener, '#!/bin/sh\nprintf "%s\\n" "$@" >> {}\n'.format(shlex.quote(self.opened)))
        os.chmod(opener, 0o700)
        write_text(self.config_file,
                   "return {{\n  hooks = {{ port = {} }},\n"
                   "  notifications = {{ enabled = false }},\n"
                   "  sound = {{ enabled = false }},\n"
                   "  review = {{ auto = false }},\n"
                   "  practice = \"propose\",\n"
                   "  mouse = {{ copy = {}, open = {} }},\n{}}}\n".format(
                       self.port, json.dumps(shlex.join(["tee", self.copied])),
                       json.dumps(shlex.join([opener])), extra))

    def scratch_repository(self, name):
        """A new git repository under the journey's directory, with one commit."""
        path = os.path.join(self.workdir, name)
        os.makedirs(path)
        write_text(os.path.join(path, "README.md"), "# " + name + "\n")
        for args in (["init", "-q", "-b", "main"], ["add", "-A"], ["commit", "-q", "-m", "init"]):
            done = self.run(["git", "-C", path, *args], env=self.env)
            if done.returncode != 0:
                raise RuntimeError("git: " + done.stderr)
        return path

    # ---- output -----------------------------------------------------------------

    def say(self, text):
        print(text, flush=True)

    def address_taken(self, name, address):
        """A session of the run that the harness did not start itself has a process number whose
        address is somebody's: it cannot be started again from here."""
        self.taken.append(address)
        self.say("{}{} is the socket of a session that ended, not of this run, and a session of this run "
                 "has the process {}: what volee writes to it by its socket cannot arrive. Nothing was "
                 "done to that file.".format(TAKEN, address, name[:-len(".sock")]))

    def check(self, what, passed, seen=""):
        """Records one check and says how it went. Returns whether it passed."""
        self.results.append((what, bool(passed)))
        self.clock.append((time.time(), what))
        self.say(("PASS " if passed else "FAIL ") + what + (": " + str(seen) if seen else ""))
        if not passed and not self.first_failure_shown:
            self.first_failure_shown = True
            self.show_screens("at the first failure")
        return bool(passed)

    def show_screens(self, when):
        """Prints every screen of the run as it is now. The screens printed at the end of
        a failed run are those of the end of the run, not of the moment that failed."""
        for title, pane in self.windows():
            try:
                if pane.runs():
                    pane.show("{}: {}".format(when, title))
            except Exception as error:  # a screen that cannot be read must not hide the failure
                self.say("{}: {}: unreadable ({})".format(when, title, error))
        show_logs(self.say, self.state_dir, when, bool(os.environ.get("VOLEE_JOURNEY_LOG")))
        self.show_daemon_state(when)

    def show_daemon_state(self, when):
        """Prints what the daemon knew: the reports to parents, the last hook events and the
        last Journal lines. The run's directory goes away with it."""
        reports = os.path.join(self.state_dir, "child-reports.json")
        if os.path.exists(reports):
            with open(reports, errors="replace") as handle:
                self.say("----- {}: child-reports.json\n{}".format(when, handle.read()))
        database = os.path.join(self.state_dir, "volee.db")
        if not os.path.exists(database):
            return
        try:
            store = sqlite3.connect("file:" + database + "?mode=ro", uri=True, timeout=5)
            for title, query in (
                    ("hook events", "SELECT seq, received_at, event, session_id FROM hook_events "
                                    "ORDER BY seq DESC LIMIT 60"),
                    ("Journal", "SELECT at, kind, ok, message FROM journal ORDER BY id DESC LIMIT 40")):
                self.say("----- {}: the last {}".format(when, title))
                for row in reversed(store.execute(query).fetchall()):
                    self.say("  " + "  ".join(str(cell) for cell in row))
            store.close()
        except sqlite3.Error as error:  # must not hide the failure
            self.say("{}: the database is unreadable ({})".format(when, error))

    def require(self, what, passed, seen=""):
        """A check the rest of the journey rests on: the journey ends if it fails."""
        if not self.check(what, passed, seen):
            raise Stop()

    # ---- processes and waiting ----------------------------------------------------

    def run(self, command, env=None, cwd=None, timeout=120):
        if command[0] == "rex" and self.guard.fenced:
            raise RuntimeError("what Rex starts is outside the fence: give J.main rex=True")
        try:
            return subprocess.run(command, env=self.env if env is None else env,
                                  cwd=cwd or self.workdir, capture_output=True, text=True,
                                  check=False, timeout=timeout)
        except subprocess.TimeoutExpired as error:
            return subprocess.CompletedProcess(command, 124, "", str(error))

    def volee(self, *args, cwd=None):
        """Runs a command of the volee under test, on the journey's own directories."""
        return self.run([self.binary, *args], cwd=cwd)

    def wait(self, ready, timeout, every=0.3):
        """Polls `ready` until it returns something true, or `timeout` seconds pass."""
        end = time.time() + timeout
        while True:
            value = ready()
            if value:
                return value
            if time.time() >= end:
                return None
            time.sleep(every)

    def wait_unless_checked(self, ready, timeout, every, session_id, halted):
        """`wait`, for what an agent in the auto mode has to do. When the automatic check of
        Claude Code refused a call of that session, and the agent then stays `halted` (at rest, or
        asking the person) for `REFUSED_FOR` seconds without `ready`, nothing more will come: the
        journey ends there, NOT PROVEN, neither red nor green, in place of waiting to its last
        second for a red that says nothing of volee. The journey never gets round that check and
        never changes a permission mode to pass: it is played again."""
        since = [None]

        def look():
            value = ready()
            if value:
                return value
            calls = refused(tool_calls(transcript(self.claude_config, session_id)))
            if not (calls and halted()):
                since[0] = None
            elif since[0] is None:
                since[0] = time.time()
            elif time.time() - since[0] >= REFUSED_FOR:
                last = calls[-1]
                raise Checked("the automatic check of Claude Code refused {} of the agent ({}: {}), "
                              "which then stopped".format(
                                  "a call" if len(calls) == 1 else "{} calls".format(len(calls)),
                                  last["name"], " ".join(str(last["input"].get("command") or
                                                             sorted(last["input"])).split())[:160]))
            return None
        return self.wait(look, timeout, every)

    def still(self, read, quiet=2, timeout=30):
        """Polls `read` until it has returned the same for `quiet` seconds; returns
        it, or None when it never came to rest."""
        last, since, end = read(), time.time(), time.time() + timeout
        while time.time() < end:
            time.sleep(0.3)
            now = read()
            if now != last:
                last, since = now, time.time()
            elif time.time() - since >= quiet:
                return last
        return None

    # ---- the daemon ---------------------------------------------------------------

    def daemon_status(self):
        done = self.volee("daemon", "status")
        found = re.search(r"\(pid (\d+)\)", done.stdout)
        if found:
            self.daemon_pid = int(found.group(1))
            self.daemon = ours.known(self.daemon_pid, self.workdir)
        return done

    def start_daemon(self):
        """Starts the journey's own daemon, as `volee daemon start` does."""
        done = self.volee("daemon", "start")
        self.daemon_status()
        return done.returncode == 0

    def stop_daemon(self):
        if not os.path.exists(self.socket) and self.daemon_pid is None:
            return True
        self.daemon_status()
        self.volee("daemon", "stop")
        if self.daemon_pid and not self.wait(lambda: not (
                ours.runs(self.daemon) if self.daemon else alive(self.daemon_pid)), 15):
            ours.send(self.daemon, signal.SIGKILL)
            return False
        return True

    def events(self, session_id=None):
        """The hook events the daemon stored (`volee events --json`)."""
        args = ["events", "--json"] + (["--session", session_id] if session_id else [])
        try:
            data = json.loads(self.volee(*args).stdout or "[]")
        except json.JSONDecodeError:
            return []
        return data if isinstance(data, list) else data.get("events", [])

    # ---- terminals ------------------------------------------------------------------

    def tmux(self, *args):
        return self.run(["tmux", "-L", self.tmux_name, "-f", "/dev/null", *args], env=self.env)

    def window(self, command, cwd=None, cols=200, rows=50, name="window"):
        """Runs `command` (a list of words) in a new window of the private tmux server,
        with volee's environment, and returns its pane. `cols` and `rows` set the size
        of the first window, which the later ones share."""
        cwd = cwd or (self.sandbox.path if self.sandbox else self.workdir)
        line = shlex.join(command)
        place = ["-P", "-F", "#{window_id}", "-n", name, "-c", cwd]
        if not self.tmux_started:
            done = self.tmux("new-session", "-d", "-s", "j", "-x", str(cols), "-y", str(rows),
                             *place, line)
            self.tmux_started = done.returncode == 0
        else:
            done = self.tmux("new-window", "-d", "-t", "j:", *place, line)
        if done.returncode != 0:
            raise RuntimeError("tmux: " + done.stderr.strip())
        pane = TmuxPane(self, done.stdout.strip())
        self.tmux("set-option", "-g", "default-shell", "/bin/sh")
        return pane

    def windows(self):
        """Every window of the private tmux server, as (name, pane): those the
        journey opened, and those volee opened (a worker's tab, a proposed command)."""
        if not self.tmux_started:
            return []
        listed = self.tmux("list-windows", "-a", "-F", "#{window_id} #{window_name}").stdout
        return [(name, TmuxPane(self, window)) for window, _, name in
                (line.partition(" ") for line in listed.splitlines())]

    def interface(self, *args, cwd=None, cols=200, rows=50):
        """Opens `volee` (or `volee <args>`) in a window, and returns its pane. The
        program's exit status stays readable: the window says `volee-ended N` when
        it ends, then waits."""
        script = '"$0" "$@"; echo "volee-ended $?"; exec sleep 600'
        return self.window(["sh", "-c", script, self.command, *args], cwd=cwd, cols=cols,
                           rows=rows, name="volee")

    def rex_interface(self, *args, cwd=None):
        """The same as `interface()`, in a new Rex session `rc-test-journey-<id>`."""
        label = "rc-test-journey-" + self.id + "-" + str(len(self.rex_sessions))
        # The wrapper sets the rest.
        pairs = ["{}={}".format(key, self.env[key]) for key in ("PATH", "SHELL", "TERM", "LANG", "HOME", "CLAUDE_CONFIG_DIR")]
        script = '"$0" "$@"; echo "volee-ended $?"; exec sleep 600'
        done = self.run(["rex", "new", label, "--json", "--cwd", cwd or self.workdir, "--",
                         "/usr/bin/env", *pairs, "sh", "-c", script, self.command, *args],
                        env=self.person)
        if done.returncode != 0:
            raise RuntimeError("rex: " + done.stderr.strip())
        made = json.loads(done.stdout)
        self.rex_sessions.append(made["session_id"])
        pane = RexPane(self, made["session_id"], made["initial_windows"][0]["block_ids"][0])
        self.panes.append((label, pane))
        return pane

    # ---- Claude Code --------------------------------------------------------------

    def claude_sessions(self, unfiltered=False):
        """The sessions of this journey that Claude Code lists. The run's configuration is
        its own, so `unfiltered` (for the cleanup) lists every session of the run."""
        env = dict(self.env, VJ_UNFILTERED="1") if unfiltered else None
        done = self.run([os.path.join(self.workdir, "bin", "claude"), "agents", "--json", "--all"],
                        env=env)
        try:
            return json.loads(done.stdout or "[]")
        except json.JSONDecodeError:
            return []

    def hook_settings(self):
        """A settings file that makes a session report to the journey's daemon, as
        `volee agents setup --project` writes it, made in a throwaway repository: a session started
        with `--settings` needs nothing in the sandbox."""
        if self.hooks_json is None:
            path = self.scratch_repository("hooks")
            done = self.volee("agents", "setup", "--agent", "claude", "--project", path)
            if done.returncode != 0:
                raise RuntimeError("agents setup: " + done.stdout + done.stderr)
            self.hooks_json = os.path.join(path, ".claude", "settings.local.json")
        return self.hooks_json

    def account_file(self):
        """The account settings file of this run, as volee itself resolves it: the one
        `volee agents setup` writes, never the person's `~/.claude/settings.json`."""
        done = self.volee("agents", "status", "--agent", "claude", "--json")
        try:
            path = json.loads(done.stdout)[0].get("file") or ""
        except (json.JSONDecodeError, IndexError, AttributeError):
            path = ""
        if not path or os.path.realpath(path) == os.path.realpath(ACCOUNT_SETTINGS):
            raise RuntimeError("the run's account file is not its own: " + repr(path))
        return path

    def agent(self, label, prompt=None, mode="manual", hooks=True, sources="project,local",
              extra=(), account=False):
        """Starts a real Claude Code session in the sandbox, in a window of its own,
        as a person would in their terminal, and waits until it is listed. It is
        named `<prefix>-<label>`. `extra` is more `claude` arguments (`-w <name>`). `sources` are the settings it reads beside
        volee's hooks: never `user`, the person's own (refused). With `account`, the run's own
        account file, as `volee agents setup` wrote it, is given with `--settings`, in
        place of the hooks of `hooks`."""
        check_sources(sources)
        if account:
            hooks = False
            extra = tuple(extra) + ("--settings", self.account_file())
        name = self.prefix + "-" + label
        session_id = str(uuid.uuid4())
        self.ids.append(session_id)
        self._write_allowed()
        command = ["claude", "--model", self.model, "--name", name, "--session-id", session_id,
                   "--permission-mode", mode, "--setting-sources", sources]
        if hooks:
            command += ["--settings", self.hook_settings()]
        command += list(extra)
        if prompt:
            command += ["--", prompt]
        # The session has the number of the process that starts it. When that number is the name
        # of a socket somebody left, the shim starts nothing and says so: another try, another number.
        for attempt in range(1, TAKEN_TRIES + 1):
            said = os.path.join(self.workdir, "taken", "{}-{}".format(session_id, attempt))
            os.makedirs(os.path.dirname(said), exist_ok=True)
            pane = self.window(["env", "{}={}".format(TAKEN_VARIABLE, said)] + command, name=label)
            agent = Agent(self, name, session_id, pane)
            self.wait(lambda: os.path.exists(said) or agent.listed(), 60, 1)
            if not os.path.exists(said):
                break
            self.say("{}{} is the socket of a session that ended, not of this run, and the process that "
                     "started {} had its number: no session was started (try {} of {}). Nothing was done "
                     "to that file.".format(TAKEN, read_text(said), name, attempt, TAKEN_TRIES))
            # A server whose only window ended is gone.
            self.tmux_started = self.tmux_started and self.tmux("has-session", "-t", "j").returncode == 0
        else:
            raise AddressTaken("{} was started {} times, each time by a process whose address in {} is "
                               "somebody's".format(name, TAKEN_TRIES, SOCKETS))
        self.agents.append(agent)
        if not self.wait(agent.listed, 60, 1):
            pane.show("the session that did not start")
            raise RuntimeError("claude did not list the session " + name)
        return agent

    # ---- the end ------------------------------------------------------------------

    def cleanup(self):
        """Ends and removes everything the journey started, and nothing else."""
        sessions = self.claude_sessions(unfiltered=True)
        # Only what is proven to be the run's: a session may have ended since it was listed.
        left = [ours.known(session["pid"], self.workdir) for session in sessions if session.get("pid")]
        left = [process for process in left if process]
        for session in sessions:
            if session.get("kind") == "background" and session.get("id"):
                if session.get("pid"):
                    self.run([self.claude_program, "stop", session["id"]])
                self.run([self.claude_program, "rm", session["id"]])
        if self.tmux_started:
            where = self.tmux("display-message", "-p", "#{socket_path}").stdout.strip()
            self.tmux("kill-server")
            # The server leaves its socket file behind.
            if where.endswith(self.tmux_name):
                try:
                    os.remove(where)
                except OSError:
                    pass
        for session in self.rex_sessions:
            self.run(["rex", "kill", session], env=self.person)
        if not self.wait(lambda: not any(map(ours.runs, left)), 15):
            for process in filter(ours.runs, left):
                ours.send(process, signal.SIGTERM)
        self.addresses.close()
        self.check("no session of the journey is left running",
                   self.wait(lambda: not any(map(ours.runs, left)), 10))
        # A session that ends runs its last hooks: the daemon stops after them.
        time.sleep(1)
        self.check("the journey's daemon stops", self.stop_daemon())
        self.stop_claude_daemon()
        if self.sandbox:
            self.sandbox.restore()
            self.sandbox.check_restored()
        self.keep_proofs()
        self.guard.check(self)
        shutil.rmtree(self.workdir, ignore_errors=True)

    # ---- the run's background daemon, and what is kept ------------------------------------

    def daemon_keys(self):
        """The keys the run's Claude Code background daemon can have: the hash of its
        configuration directory as written, and of its real path."""
        return sorted({daemon_key(self.claude_config), daemon_key(os.path.realpath(self.claude_config))})

    def daemon_sockets(self):
        """The sockets of the run's own background daemon that exist."""
        return [path for path in (os.path.join(DAEMON_ROOT, key) for key in self.daemon_keys())
                if os.path.exists(path)]

    def daemon_pids(self):
        """The pids of the `daemon run` processes that hold a socket of the run's keys."""
        listed = subprocess.run(["ps", "-axww", "-o", "pid=,command="], capture_output=True,
                                text=True, check=False).stdout
        found = []
        for line in listed.splitlines():
            pid, _, command = line.strip().partition(" ")
            if pid.isdigit() and " daemon run" in " " + command and is_claude_program(command):
                if Guard.daemon_key_of(int(pid)) in self.daemon_keys():
                    found.append(int(pid))
        return found

    @staticmethod
    def claude_helpers():
        """pid -> command of every Claude Code background daemon or helper in the process table
        (`daemon run`, `bg-pty-host`, `bg-spare`), whoever's: by `ps`, not by sockets."""
        listed = subprocess.run(["ps", "-axww", "-o", "pid=,command="], capture_output=True,
                                text=True, check=False).stdout
        found = {}
        for line in listed.splitlines():
            pid, _, command = line.strip().partition(" ")
            if pid.isdigit() and is_claude_program(command) and (
                    "bg-pty-host" in command or "bg-spare" in command or " daemon run" in " " + command):
                found[int(pid)] = command[:140]
        return found

    def helpers_left(self):
        """The helpers the run started and that still run: not there before the run."""
        keys = self.daemon_keys()
        return {pid: command for pid, command in self.claude_helpers().items()
                if pid not in self.helpers_before
                and (any("/" + key + "/" in command for key in keys)
                     or self.workdir in command or Guard.daemon_key_of(pid) in keys)}

    def stop_claude_daemon(self):
        """Stops the Claude Code background daemon of this run (keyed by its configuration
        directory, never the person's), and checks that nothing of its key is left."""
        had = bool(self.daemon_sockets() or self.daemon_pids() or self.helpers_left())
        by = "no daemon was running"
        if had and self.guard.fenced:
            loose = [pid for pid in self.helpers_left() if not fence.inside(pid) and alive(pid)]
            self.check("Claude Code's background service of the run is inside the fence",
                       not loose, loose or "")
        if had:
            # `--any`: without it a daemon started by a `claude --bg` ("transient") is refused.
            # It acts on the account of CLAUDE_CONFIG_DIR, which is the run's own.
            done = self.run([self.claude_program, "daemon", "stop", "--any"], timeout=60)
            by = "`claude daemon stop --any` (exit {}: {})".format(
                done.returncode, " ".join((done.stdout + done.stderr).split())[:80])
        gone = self.wait(lambda: not self.daemon_sockets() and not self.daemon_pids(), 20)
        if had and not gone:
            for pid in self.daemon_pids():  # Its own, by the key it holds: never another.
                process = ours.known(pid, lambda one: Guard.daemon_key_of(one) in self.daemon_keys())
                if process:
                    ours.send(process, signal.SIGTERM)
            by = "SIGTERM on the pids that hold its key (`claude daemon stop` did not do it)"
            gone = self.wait(lambda: not self.daemon_pids(), 10)
        self.daemon_stopped_by = by
        self.say("daemon of the run (key {}): stopped by {}".format(",".join(self.daemon_keys()), by))
        self.check("the run's own Claude Code daemon is stopped and nothing of its key is left",
                   bool(gone), self.daemon_sockets() or "")
        # By `ps` and not by sockets: no daemon, `bg-pty-host` or `bg-spare` of the run is left.
        left = self.wait(lambda: not self.helpers_left(), 15)
        self.check("by ps: no `claude daemon run`, bg-pty-host or bg-spare started by the run is "
                   "left", bool(left), list(self.helpers_left().values())[:3] or "")

    def keep_proofs(self):
        """Copies what the proofs need out of the run, to VOLEE_JOURNEY_PROOFS when it is set
        (the transcripts, the calls of claude), says the errors of the test account, then checks that the test token is in no file of
        the run nor of that copy."""
        for path in glob.glob(os.path.join(self.claude_config, "projects", "*", "*.jsonl")):
            for what in account_errors(entries_of(path)):
                self.say(ACCOUNT + what)
        proofs = os.environ.get("VOLEE_JOURNEY_PROOFS")
        kept = []
        if proofs:
            dest = os.path.join(proofs, self.name + "-" + self.id)
            for path in glob.glob(os.path.join(self.claude_config, "projects", "*", "*.jsonl")):
                target = os.path.join(dest, "transcripts", os.path.basename(path))
                os.makedirs(os.path.dirname(target), exist_ok=True)
                shutil.copyfile(path, target)
            log = os.path.join(self.workdir, "claude-argv.log")
            if os.path.exists(log):
                os.makedirs(dest, exist_ok=True)
                shutil.copyfile(log, os.path.join(dest, "claude-argv.log"))
            kept = [dest]
        if SECRET[0]:
            self.check("the test token is in no file of the run, nor in what was kept",
                       not token_in([self.workdir] + kept, SECRET[0]))


class Stop(Exception):
    """A check the journey rests on failed."""


def arguments(description=None, argv=None):
    """The command line every journey and the runner share."""
    parser = argparse.ArgumentParser(description=description,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--volee", help="the binary under test (default: built from this "
                                        "checkout, release profile)")
    parser.add_argument("--model", default="haiku", help="the model of the throwaway agents")
    parser.add_argument("--keep", action="store_true",
                        help="leave everything running at the end, to look at it")
    return parser.parse_args(argv)


class Interruptions:
    """What ctrl+c and SIGTERM do to a run: the first ends it, and none ends its cleanup, which
    would leave volee, its daemon and Claude Code's running for hours. Those are only noted: such
    a run fails."""

    def __init__(self):
        self.cleaning = False
        self.late = 0

    def __call__(self, _signal, _frame):
        if self.cleaning:
            self.late += 1
            return
        self.cleaning = True
        raise KeyboardInterrupt

    def watch(self):
        for number in (signal.SIGINT, signal.SIGTERM):
            signal.signal(number, self)


def as_the_person():
    """Goes on in a process with a terminal of its own and none of this one's ancestors, and
    exits with its status. A journey does what the person does, and volee knows them by just
    that: an agent that runs a journey is no person, and has no terminal (ADR 0059)."""
    master, terminal = pty.openpty()
    reads, writes = os.pipe()
    sys.stdout.flush()
    sys.stderr.flush()
    first = os.fork()
    if first:
        os.close(writes)
        os.waitpid(first, 0)
        with os.fdopen(reads) as said:
            # Told by our own child, of the child it waits for: it has not ended yet.
            journey = ours.read(int(said.readline()))

            def passed_on(number, _frame):
                ours.send(journey, number)
            for number in (signal.SIGINT, signal.SIGTERM):
                signal.signal(number, passed_on)
            sys.exit(int(said.readline() or 1))
    if os.fork():
        os._exit(0)
    # The leader of a session keeps its terminal for as long as it runs: it only waits.
    os.setsid()
    fcntl.ioctl(terminal, termios.TIOCSCTTY, 0)
    journey = os.fork()
    if journey:
        os.write(writes, "{}\n".format(journey).encode())
        for number in (signal.SIGINT, signal.SIGTERM):
            signal.signal(number, signal.SIG_IGN)
        status = os.waitstatus_to_exitcode(os.waitpid(journey, 0)[1])
        os.write(writes, "{}\n".format(status if status >= 0 else 1).encode())
        os._exit(0)
    os.close(writes)
    os.close(reads)
    os.close(master)


class AddressTaken(SystemExit):
    """A session the harness starts could not have an address of its own: see `Journey.agent`."""


class Checked(SystemExit):
    """The automatic check of Claude Code stopped an agent of the journey: see
    `Journey.wait_unless_checked`."""


# What a line of a run begins with when it says how long the journey waited before a check.
WAITED = "waited: "


def waits(clock, started, ended, most=8, least=5):
    """Where the time of a journey went, from when each of its checks was made (`clock`): the
    longest waits before a check, as lines. A check that follows another at once waited for nothing;
    one that comes 90 s later is where to look. Nothing is judged."""
    gaps, last = [], started
    for at, what in clock:
        gaps.append((at - last, what))
        last = at
    long = sorted((gap for gap in gaps if gap[0] >= least), reverse=True)[:most]
    lines = ["{}{:.0f} s before: {}".format(WAITED, seconds, what[:110]) for seconds, what in long]
    if lines:
        lines.append("{}these {} are {:.0f} s of {:.0f}".format(
            WAITED, len(long), sum(seconds for seconds, _ in long), ended - started))
    return lines


def verdict(name, results, seconds, stopped=None, taken=()):
    """What a run says at its end, and its exit status. `stopped` is why it could not go on: the
    checks of its cleaning passed, and they prove nothing of volee, so they are not counted.
    `taken` are the addresses of its sessions that were somebody's (`Addresses`): a run that is
    green proved all it had to, and one that is not was NOT PLAYED, neither red nor green, for what
    volee wrote to such a session could not arrive. It is to play again. So is one that the automatic
    check of Claude Code stopped (`Checked`): NOT PROVEN."""
    failed = [what for what, passed in results if not passed]
    not_played = isinstance(stopped, AddressTaken) or bool(taken and (failed or stopped is not None))
    if not_played:
        lines = ["{}: NOT PLAYED, {}{}".format(name, TAKEN, stopped if isinstance(stopped, AddressTaken)
                                               else ", ".join(taken))]
    elif isinstance(stopped, Checked) and not failed:
        # A check that failed before stays red: that refusal had no part in it.
        return ["{}: NOT PROVEN, {}{}".format(name, CHECKED, stopped)], NOT_PROVEN
    elif stopped is not None:
        lines = ["{}: NOT RUN to its end, nothing is proven: {}".format(name, stopped)]
    else:
        lines = ["{}: {}/{} checks passed in {:.0f} s".format(
            name, len(results) - len(failed), len(results), seconds)]
    return (lines + ["failed: " + what for what in failed],
            NOT_PLAYED if not_played else 1 if failed or not results or stopped is not None else 0)


def play(journey, run, sandbox=None, keep=False):
    """Runs `run(journey)` and cleans up, whatever happens. Returns why it could not go on, when
    something the journey needs is not there."""
    interruptions, stopped = Interruptions(), None
    interruptions.watch()
    try:
        journey.check_account_isolated()
        journey.check_home_closed()
        # VOLEE_JOURNEY_SANDBOX puts a journey in another sandbox than its own, when the
        # usual one is taken by a run that is going on.
        sandbox = sandbox and os.environ.get("VOLEE_JOURNEY_SANDBOX") or sandbox
        if sandbox:
            journey.use(sandbox)
        run(journey)
    except Stop:
        pass
    except SystemExit as cannot:  # Something the journey needs is not there.
        stopped = cannot
    except KeyboardInterrupt:
        journey.check("the run was stopped at once because the person's settings.json changed"
                      if journey.guard.tripped else "the run was not interrupted",
                      False)
    except Exception:  # A broken journey is a failed one, and still cleans up.
        traceback.print_exc()
        journey.check("the journey runs to its end", False)
    finally:
        interruptions.cleaning = True
        if any(not passed for _, passed in journey.results):
            rex = [entry for entry in journey.panes if isinstance(entry[1], RexPane)]
            for title, pane in journey.windows() + rex:
                if pane.runs():
                    pane.show("at the failure: " + title)
        if keep:
            journey.say("kept: tmux -L {} attach · state in {}".format(journey.tmux_name,
                                                                       journey.workdir))
        else:
            journey.cleanup()
        if interruptions.late:
            journey.first_failure_shown = True  # Its screens and its folder are gone.
            journey.check("the run was not interrupted while it cleaned up", False)
    return stopped


def main(name, run, sandbox=None, description=None, rex=False, lists_tmp=False):
    """Runs one journey, `run(journey)`, cleans up and exits: 0 when every check
    passed. It runs inside the fence where there is one, unless it opens panes in `rex`. With
    `lists_tmp` it may see the names in /tmp, above the home of the run: for one with no agent."""
    if lists_tmp:
        PROTECTED.unlisted.remove("/tmp")
    args = arguments(description)
    if fence.inside():
        if not fence.VARIABLE in os.environ or not fence.try_canary():
            raise SystemExit("this sandbox is not the fence of the journeys: nothing was run")
    elif fence.available() and not rex:
        proofs = os.environ.get("VOLEE_JOURNEY_PROOFS")
        if proofs:
            os.makedirs(proofs, exist_ok=True)
            proofs = os.environ["VOLEE_JOURNEY_PROOFS"] = os.path.abspath(proofs)
        # Nothing is built inside: neither the sources nor cargo can be read. The last word wins.
        binary = os.path.abspath(args.volee) if args.volee else build()
        PROTECTED.readable.append(os.path.realpath(binary))
        fence.witness(WITNESS)
        os.environ[DOORS] = os.pathsep.join(doors())
        sys.stdout.flush()
        # From a folder that is open: Python does not start in one it cannot read.
        sys.exit(fence.run([sys.executable, os.path.abspath(sys.argv[0]), *sys.argv[1:], "--volee", binary],
                           PROTECTED, [proofs] if proofs else [], cwd=os.path.dirname(os.path.abspath(__file__))))
    elif os.environ.get("VOLEE_JOURNEY_UNFENCED") != "1":
        raise SystemExit("not run: {}. Nothing would refuse what touches your own Claude Code; "
                         "VOLEE_JOURNEY_UNFENCED=1 runs it all the same".format(
                             "Rex starts its panes outside the fence" if rex
                             else "this system has no fence"))
    else:
        print("no fence ({}): the person's files are compared before and after; do not use your "
              "own volee or change Claude Code's settings meanwhile".format(
                  "Rex starts its panes outside it" if rex else "this system has none"), flush=True)
    as_the_person()
    # No token, no run, and never a fallback to the person's own account.
    SECRET[0] = load_token()
    sys.stdout = Redactor(sys.stdout, SECRET[0])
    sys.stderr = Redactor(sys.stderr, SECRET[0])
    binary = os.path.abspath(args.volee) if args.volee else build()
    journey = Journey(name, binary, model=args.model, keep=args.keep)
    # What the journey runs by itself, git and a compiler among them, is at home there too: the
    # settings and the temporary files of the person are closed.
    os.environ.update(TMPDIR=journey.person["TMPDIR"], PATH=journey.person["PATH"],
                      GIT_CONFIG_GLOBAL=os.path.join(journey.home, ".gitconfig"))
    started = time.time()
    stopped = play(journey, run, sandbox, args.keep)
    lines, status = verdict(name, journey.results, time.time() - started, stopped, journey.taken)
    for line in waits(journey.clock, started, time.time()) + lines:
        journey.say(line)
    sys.exit(status)


def digest(path):
    """A short print of a file's content, to say it did not change; None when there is none, or when
    the fence refuses to read it, as it does for all that is the person's."""
    try:
        text = read_text(path)
    except PermissionError:
        return None
    return None if text is None else hashlib.sha256(text.encode()).hexdigest()[:12]


def account_left_alone(before):
    """Whether this run left the person's `~/.claude/settings.json` alone: `before` is its
    `digest` when the run started. Inside the fence only the person can have changed it."""
    return fence.inside() or digest(ACCOUNT_SETTINGS) == before
