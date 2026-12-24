"""Upgrade safety: installing this volee over an earlier one (0.18) touches nothing of it.

A fake home holds what 0.18 leaves: its database (schema version 1, in WAL mode), its
`config.toml`, and a fake daemon that answers on its socket. This volee runs with its
default paths (no variable says otherwise), then pointed at the earlier state. It must
run beside the earlier install, or refuse it with a remedy; never migrate it, never
stop its daemon, never add a file to its directory.

No agent, no sandbox, no model: nothing here needs Claude Code.

    python3 journeys/upgrade_safety.py
"""
import hashlib
import json
import os
import socket
import sqlite3
import threading

import journey as J

CONFIG_TOML = '[agents]\npermission_mode = "auto"\n'


class EarlierDaemon:
    """Answers as the daemon of 0.18 (protocol 1) to whoever connects, and says what it
    was asked."""

    def __init__(self, path):
        self.path = path
        self.asked = []
        self.server = socket.socket(socket.AF_UNIX)
        self.server.bind(path)
        self.server.listen(8)
        self.thread = threading.Thread(target=self._accept, daemon=True)
        self.thread.start()

    def _accept(self):
        while True:
            try:
                connection, _ = self.server.accept()
            except OSError:
                return
            threading.Thread(target=self._serve, args=(connection,), daemon=True).start()

    def _serve(self, connection):
        with connection, connection.makefile("rw", encoding="utf-8") as stream:
            for line in stream:
                try:
                    request = json.loads(line)
                except json.JSONDecodeError:
                    continue
                if request.get("method") != "probe":
                    self.asked.append(request.get("method"))
                answer = {"jsonrpc": "2.0", "id": request.get("id"),
                          "result": {"version": "0.18.0", "protocol": 1, "pid": 4242,
                                     "started_at": 1, "harnesses": []}}
                try:
                    stream.write(json.dumps(answer) + "\n")
                    stream.flush()
                except OSError:
                    return

    def answers(self):
        """Whether it still accepts a connection and answers."""
        try:
            with socket.socket(socket.AF_UNIX) as probe:
                probe.settimeout(3)
                probe.connect(self.path)
                probe.sendall(b'{"jsonrpc":"2.0","id":1,"method":"probe"}\n')
                return b"0.18.0" in probe.recv(4096)
        except OSError:
            return False

    def stop(self):
        self.server.close()


def make_database(path, wal):
    """A database of 0.18: schema version 1, WAL mode. With `wal`, its newest rows are
    still in the `-wal` file, as when that daemon was killed."""
    build = path + ".build"
    connection = sqlite3.connect(build)
    connection.execute("PRAGMA journal_mode = WAL")
    connection.execute("PRAGMA wal_autocheckpoint = 0")
    connection.executescript(
        "CREATE TABLE events (seq INTEGER PRIMARY KEY, at INTEGER, kind TEXT, agent TEXT, "
        "payload TEXT); CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);")
    connection.execute("INSERT INTO events (at, kind, payload) VALUES (1, 'x', '{}')")
    connection.execute("PRAGMA user_version = 1")
    connection.commit()
    if wal:
        with open(build, "rb") as source, open(path, "wb") as target:
            target.write(source.read())
        with open(build + "-wal", "rb") as source, open(path + "-wal", "wb") as target:
            target.write(source.read())
    connection.close()
    if not wal:
        os.replace(build, path)
    for leftover in (build, build + "-wal", build + "-shm"):
        if os.path.exists(leftover):
            os.remove(leftover)


def fingerprint(home):
    """What the earlier install holds, byte for byte: its configuration and its state
    directory, but for what this volee adds (`config.lua`, the `daemon` directory) and
    the socket, which only names a listener."""
    found = {}
    for top in (".config/volee", ".local/state/volee"):
        for directory, folders, files in os.walk(os.path.join(home, top)):
            if directory == os.path.join(home, ".local/state/volee"):
                folders[:] = [name for name in folders if name != "daemon"]
            for name in files:
                if name in ("config.lua", "volee.sock", "tui.json", "repos.json"):
                    continue
                path = os.path.join(directory, name)
                with open(path, "rb") as file:
                    found[os.path.relpath(path, home)] = hashlib.sha256(file.read()).hexdigest()
    return found


class Install:
    """One fake home with the earlier install in it."""

    def __init__(self, j, name, wal):
        self.j = j
        self.name = name
        self.wal = wal
        self.home = os.path.join(j.workdir, name)
        self.state = os.path.join(self.home, ".local", "state", "volee")
        self.config = os.path.join(self.home, ".config", "volee")
        os.makedirs(self.state)
        os.makedirs(self.config)
        J.write_text(os.path.join(self.config, "config.toml"), CONFIG_TOML)
        make_database(os.path.join(self.state, "volee.db"), wal)
        self.socket = os.path.join(self.state, "volee.sock")
        self.daemon = EarlierDaemon(self.socket)
        # This volee's own config.lua: only a hook port of its own, never the default one,
        # where the person's own daemon may listen.
        J.write_text(os.path.join(self.config, "config.lua"),
                     "return {{ hooks = {{ port = {} }}, notifications = {{ enabled = false }}, "
                     "review = {{ auto = false }} }}\n".format(j.port))
        self.before = fingerprint(self.home)
        self.listing = sorted(os.listdir(self.state))
        # `volee` by that name, found nowhere else, with nothing that says where to keep files.
        bin_dir = os.path.join(self.home, "pbin")
        os.makedirs(bin_dir)
        self.volee_path = os.path.join(bin_dir, "volee")
        os.symlink(j.binary, self.volee_path)
        # First on the PATH: an interface asks the `volee` it finds there for its version, and
        # the one the person has installed must never be run.
        self.env = dict(j.person, HOME=self.home,
                        PATH=bin_dir + os.pathsep + j.person["PATH"])

    def run(self, *args, extra=None):
        env = dict(self.env, **(extra or {}))
        return self.j.run([self.volee_path, *args], env=env, cwd=self.home, timeout=60)

    def said(self, *args, extra=None):
        done = self.run(*args, extra=extra)
        return done, done.stdout + done.stderr

    def untouched(self, what, beside=()):
        """The earlier database, its log, its configuration are as they were, and its
        state directory holds nothing new, but `beside`."""
        now = fingerprint(self.home)
        listing = sorted(os.listdir(self.state))
        expected = sorted(set(self.listing) | set(beside))
        self.j.check("{}: {}: the earlier files are byte for byte as they were".format(self.name, what),
                     now == self.before,
                     [path for path in set(now) | set(self.before)
                      if now.get(path) != self.before.get(path)])
        self.j.check("{}: {}: nothing was added to its state directory".format(self.name, what),
                     listing == expected, "{} vs {}".format(listing, expected))

    def tui_window(self, extra=None):
        """`volee` in a window, with this home and only the variables named."""
        pairs = ["HOME=" + self.home, "PATH=" + self.env["PATH"], "TERM=xterm-256color",
                 "LANG=en_US.UTF-8"] + ["{}={}".format(k, v) for k, v in (extra or {}).items()]
        script = '"$0" "$@"; echo "volee-ended $?"; exec sleep 600'
        return self.j.window(["env", "-i", *pairs, "sh", "-c", script, self.volee_path],
                             cwd=self.home, cols=120, rows=30, name=self.name)


def scenario(j, name, wal):
    install = Install(j, name, wal)
    label = name + ": "
    try:
        j.check(label + "the fixture is what 0.18 leaves (database in WAL mode)",
                os.path.exists(os.path.join(install.state, "volee.db"))
                and os.path.exists(os.path.join(install.state, "volee.db-wal")) == wal
                and not os.path.exists(os.path.join(install.state, "volee.db-shm")))

        # ---- default paths: beside it, never over it ---------------------------------
        done, text = install.said("daemon", "status")
        j.check(label + "status at default paths says nothing runs there",
                "not running" in text and done.returncode == 0, text.strip()[:200])
        done, text = install.said("daemon", "stop")
        j.check(label + "`daemon stop` at default paths says it is not running, exit 0",
                "not running" in text and done.returncode == 0, text.strip()[:200])
        j.check(label + "the earlier daemon was not even asked", install.daemon.asked == [],
                install.daemon.asked)
        done, text = install.said("doctor")
        j.check(label + "`doctor` reports the earlier database, left there",
                "database of volee 0.18 or earlier" in text and "it is left as it is" in text
                and os.path.join(install.state, "volee.db") in text, text.strip()[-400:])
        install.untouched("after status, stop and doctor")

        done, text = install.said("daemon", "start")
        j.check(label + "its own daemon starts", done.returncode == 0 and "Started" in text,
                text.strip()[:200])
        done, text = install.said("daemon", "status")
        own = os.path.join(install.state, "daemon", "volee.db")
        j.check(label + "the daemon uses a database of its own, in a directory of its own",
                own in text and os.path.exists(own), text.strip()[:300])
        j.check(label + "the earlier daemon is still alive and was never asked",
                install.daemon.answers() and install.daemon.asked == [], install.daemon.asked)
        done, text = install.said("daemon", "stop")
        j.check(label + "`daemon stop` stops its own daemon", "Stopped" in text, text.strip()[:200])
        j.check(label + "the earlier daemon is still alive after it, and was not asked",
                install.daemon.answers() and install.daemon.asked == [], install.daemon.asked)
        install.untouched("after its own daemon ran", beside=["daemon"])

        # ---- the TUI at default paths ------------------------------------------------
        ui = install.tui_window()
        j.check(label + "the interface opens at default paths, next to the earlier install",
                ui.sees("VOLEE", "daemon ok", timeout=40), ui.screen()[-300:])
        ui.keys("q")
        j.check(label + "q leaves", ui.sees("volee-ended 0"))
        install.said("daemon", "stop")
        install.untouched("after the interface ran", beside=["daemon"])

        # ---- pointed at the earlier state: refuse, with the remedy -------------------
        pointed = {"VOLEE_STATE_DIR": install.state}
        refused = []
        for args in (["daemon", "run"], ["daemon", "start"], ["daemon", "stop"],
                     ["daemon", "status"], ["ls"], ["events"], ["doctor"]):
            done, text = install.said(*args, extra=pointed)
            if done.returncode == 0 or "volee 0.18 or earlier" not in text \
                    or "VOLEE_STATE_DIR" not in text:
                refused.append((" ".join(args), done.returncode, text.strip()[:160]))
        j.check(label + "pointed at the earlier state, every command refuses and says "
                "what to do (unset VOLEE_STATE_DIR or point it elsewhere)", not refused, refused)
        j.check(label + "the earlier daemon was not asked anything", install.daemon.asked == [],
                install.daemon.asked)
        ui = install.tui_window(pointed)
        j.check(label + "the interface refuses it too, on screen",
                j.wait(lambda: all(text in "".join(ui.screen().split()) for text in (
                    "volee0.18orearlier", "VOLEE_STATE_DIR", "volee-ended1")), 30),
                ui.screen()[-400:])
        install.untouched("after being pointed at it", beside=["daemon"])

        # ---- a socket that leads to the earlier daemon -------------------------------
        done, text = install.said("daemon", "stop", extra={"VOLEE_SOCKET": install.socket})
        j.check(label + "a socket that leads to the earlier daemon: `daemon stop` refuses",
                done.returncode != 0 and "it was not stopped" in text, text.strip()[:200])
        j.check(label + "it only asked what it was, and the daemon is still alive",
                install.daemon.asked == ["daemon.status"] and install.daemon.answers(),
                install.daemon.asked)
        install.untouched("after a stop aimed at its socket", beside=["daemon"])
    finally:
        install.daemon.stop()
        install.said("daemon", "stop")


def run(j):
    # Neither fixture is ever given a variable that moves volee's files.
    scenario(j, "wal-install", wal=True)
    scenario(j, "clean-install", wal=False)


if __name__ == "__main__":
    J.main("upgrade-safety", run, description=__doc__)
