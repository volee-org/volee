"""The multiplexers the `multiplexer-*` journeys run volee in: tmux, tuios and herdr, each on a
private server whose files are all in the run's folder. Not a journey.

A client of that server is shown in a window of the journey's own tmux, and every key goes
through it: what volee gets is what the multiplexer passes on. What happened is read from the
multiplexer (the pane that has the focus, the panes there are), never from volee.
"""
import json
import os
import re
import shlex
import signal
import subprocess
import time
import uuid

import common
import common as C
import journey as J
import ours
import livekit as K
import nomux as N

# What a terminal that speaks the kitty keyboard protocol sends for shift+enter, once asked.
SHIFT_ENTER = "\x1b[13;2u"


class Mux:
    """A private server. `open` starts a program in a pane of its own tab; `focused` is the pane
    a person sees."""
    name = ""

    def __init__(self, j):
        self.j = j
        self.root = os.path.join(j.workdir, "mux")
        # Everything this multiplexer writes is under the run's folder.
        self.env = dict(j.env, SHELL="/bin/sh")
        for name in ("CONFIG", "DATA", "STATE", "CACHE"):
            self.env["XDG_{}_HOME".format(name)] = os.path.join(self.root, name.lower())
        os.makedirs(self.root)
        os.makedirs(self.env["XDG_RUNTIME_DIR"], mode=0o700, exist_ok=True)

    def ask(self, *args):
        return self.j.run([self.name, *args], env=self.env)

    def client(self, command, cols=200, rows=50):
        """The multiplexer's own client, in a window of the journey's tmux."""
        pairs = ["{}={}".format(k, v) for k, v in self.env.items() if k.startswith(("XDG_", "TUIOS_", "HERDR_"))]
        pane = self.j.window(["env", "-u", "TMUX", "-u", "TMUX_PANE", *pairs, *command],
                             cols=cols, rows=rows, name=self.name)
        pane.framed = True  # See nomux.mode.
        return pane

    def shift_enter(self, ui):
        """The key as the terminal around the multiplexer sends it."""
        self.j.tmux("send-keys", "-t", ui.window, "-H", *["{:02x}".format(b) for b in SHIFT_ENTER.encode()])
        time.sleep(0.4)


class Tuios(Mux):
    name = "tuios"

    def start(self):
        self.env.update(TUIOS_SERVER="vj" + self.j.id, TUIOS_NO_DAEMON_APP="1")
        done = self.ask("new", "--detach", "work", "--cwd", self.j.workdir)
        self.j.require("a private tuios server runs", done.returncode == 0, done.stderr.strip())
        self.screen = self.client(["tuios", "attach", "work"])
        time.sleep(2)

    def call(self, verb, **params):
        return json.loads(self.ask("call", verb, json.dumps(params)).stdout or "{}")

    def open(self, name, command, cwd):
        free = next(w["workspace"] for w in self.call("list-workspaces", session="work")["workspaces"]
                    if w["window_count"] == 0)
        # The server's environment is the run's; its own PATH too.
        return self.call("new-window", session="work", name=name, workspace=free, cwd=cwd,
                         focus=False, command=command)["window_id"]

    def focus(self, pane):
        self.call("focus-window", session="work", window=pane)

    def focused(self):
        return self.call("list-windows", session="work").get("focused_window_id")

    def panes(self):
        return {w["window_id"]: w["display_name"] for w in
                self.call("list-windows", session="work").get("windows", [])}

    def size(self, pane):
        return next(((w["width"], w["height"]) for w in
                     self.call("list-windows", session="work").get("windows", [])
                     if w["window_id"] == pane), None)

    def text(self, pane):
        return self.ask("capture-pane", "-s", "work", "-w", pane).stdout

    def stop(self):
        self.ask("kill-server")


class Herdr(Mux):
    name = "herdr"

    def start(self):
        self.session = "vj" + self.j.id
        self.socket = os.path.join(self.env["XDG_CONFIG_HOME"], "herdr", "sessions", self.session, "herdr.sock")
        log = open(os.path.join(self.root, "server.log"), "w")  # Closed with the run.
        self.server = subprocess.Popen(["herdr", "--session", self.session, "server"], env=self.env,
                                       stdin=subprocess.DEVNULL, stdout=log, stderr=log)
        self.j.require("a private herdr server runs",
                       self.j.wait(lambda: os.path.exists(self.socket), 10))
        self.env["HERDR_SOCKET_PATH"] = self.socket
        time.sleep(0.5)
        self.ask("workspace", "create", "--cwd", self.j.workdir)
        self.screen = self.client(["herdr", "session", "attach", self.session])
        time.sleep(2)

    def result(self, *args):
        return json.loads(self.ask(*args).stdout or "{}").get("result", {})

    def open(self, name, command, cwd):
        pane = self.result("tab", "create", "--cwd", cwd, "--label", name, "--no-focus")["root_pane"]["pane_id"]
        time.sleep(0.7)
        self.ask("pane", "run", pane, "exec " + shlex.join(command))
        return pane

    def focus(self, pane):
        tab = self.result("pane", "get", pane)["pane"]["tab_id"]
        self.ask("tab", "focus", tab)

    def rows(self):
        return self.result("pane", "list").get("panes", [])

    def focused(self):
        shown = [t["tab_id"] for t in self.result("tab", "list").get("tabs", []) if t.get("focused")]
        return next((p["pane_id"] for p in self.rows() if p["tab_id"] in shown), None)

    def panes(self):
        names = {t["tab_id"]: t.get("label", "") for t in self.result("tab", "list").get("tabs", [])}
        return {p["pane_id"]: names.get(p["tab_id"], "") for p in self.rows()}

    def size(self, pane):
        return None

    def text(self, pane):
        return self.ask("pane", "read", pane).stdout

    def stop(self):
        self.ask("server", "stop")
        try:
            self.server.wait(5)
        except subprocess.TimeoutExpired:
            ours.send(self.server, signal.SIGTERM)


class Tmux(Mux):
    """The journey's own tmux inside another one: the same private server program, another
    socket."""
    name = "tmux"

    def ask(self, *args):
        return self.j.run(["tmux", "-L", "in" + self.j.id, "-f", self.conf, *args], env=self.env)

    def start(self):
        self.conf = os.path.join(self.root, "tmux.conf")
        # What docs/src/content/docs/reference/multiplexers.md tells a person to set for shift+enter.
        J.write_text(self.conf, "set -g extended-keys on\nset -g extended-keys-format csi-u\n"
                                "set -as terminal-features 'xterm*:extkeys'\n"
                                "set -as terminal-features 'tmux*:extkeys'\n"
                                "set -as terminal-features 'screen*:extkeys'\n")
        done = self.ask("new-session", "-d", "-s", "work", "-x", "200", "-y", "50")
        self.j.require("a private tmux server runs", done.returncode == 0, done.stderr.strip())
        self.screen = self.client(["tmux", "-L", "in" + self.j.id, "attach", "-t", "work"])
        time.sleep(1)

    def shift_enter(self, ui):
        # tmux asks the terminal around it for modifyOtherKeys, not for the kitty protocol.
        self.j.tmux("send-keys", "-t", ui.window, "-H", *["{:02x}".format(b) for b in b"\x1b[27;2;13~"])
        time.sleep(0.4)

    def open(self, name, command, cwd):
        return self.ask("new-window", "-d", "-t", "work:", "-P", "-F", "#{pane_id}", "-n", name,
                        "-c", cwd, "--", "/usr/bin/env", *command).stdout.strip()

    def focus(self, pane):
        self.ask("select-window", "-t", pane)

    def focused(self):
        return self.ask("display-message", "-p", "-t", "work", "#{pane_id}").stdout.strip()

    def panes(self):
        listed = self.ask("list-panes", "-a", "-F", "#{pane_id} #{window_name}").stdout
        return dict(line.split(" ", 1) for line in listed.splitlines())

    def size(self, pane):
        return None

    def text(self, pane):
        return self.ask("capture-pane", "-p", "-t", pane).stdout

    def stop(self):
        where = self.ask("display-message", "-p", "#{socket_path}").stdout.strip()
        self.ask("kill-server")
        if where.endswith("in" + self.j.id) and os.path.exists(where):
            os.remove(where)


class Inner:
    """A pane of the multiplexer under test, for a failure's report."""

    def __init__(self, mux, pane):
        self.mux, self.pane = mux, pane

    def show(self, title):
        self.mux.j.say("---- {}\n{}\n----".format(title, self.mux.text(self.pane)))


def start_agent(j, mux, label):
    """A real session of Claude Code in a tab of the multiplexer."""
    name, session = j.prefix + "-" + label, str(uuid.uuid4())
    j.ids.append(session)
    j._write_allowed()
    pane = mux.open(label, K.claude_command(j, name, session), j.sandbox.path)
    agent = J.Agent(j, name, session, Inner(mux, pane))
    j.agents.append(agent)
    if not j.wait(agent.listed, 60, 1):
        agent.pane.show("the session that did not start")
        raise RuntimeError("claude did not list the session " + name)
    return agent


def start_volee(j, mux):
    """volee in a tab of the multiplexer, in front of the person."""
    script = '"$0"; echo "volee-ended $?"; exec sleep 600'
    pane = mux.open("volee", ["/bin/sh", "-c", script, j.command], j.sandbox.path)
    mux.focus(pane)
    j.require("the client shows volee", j.wait(lambda: mux.focused() == pane, 10), mux.focused())
    return pane


def run(j, kind):
    """What a person does, the same in every multiplexer."""
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.require("the journey's daemon starts", j.start_daemon())
    mux = kind(j)
    try:
        mux.start()
        steps(j, mux)
    except J.Stop:
        mux.screen.show("the client of " + mux.name)
        raise
    finally:
        mux.stop()
        # The XDG_* folders are the multiplexer's: the shim takes them away from claude, which
        # would install itself there.
        j.check("claude wrote nothing in the multiplexer's own folders",
                not [f for f, _, _ in os.walk(mux.root) if os.path.basename(f) == "claude"])


def named_on_top(screen, agent, multiplexer):
    """Whether the title of the conversation with `agent` ends with the multiplexer it runs in:
    `╔═ ○ idle  <agent>  ·  repo alpha  ·  in tmux ═══ 98x26 ══╗` in a window, `━ NORMAL  ○ idle ...`
    on the whole screen. That line alone counts."""
    title = r"(?:╔═|━ (?:NORMAL|INSERT) ) .*?  " + re.escape(agent) + r"((?:  ·  .*?)?) *(?:[═━╗]|$)"
    said = re.search(title, screen, re.MULTILINE)
    return bool(said) and said[1].split("  ·  ")[-1] == "in " + multiplexer


def hears(ui):
    """Whether `/` opens the filter, which is closed again. herdr 0.8.2 loses the keys of the first
    second in a pane that has just come in front, before volee gets them: a person presses again."""
    ui.keys("/")
    if not ui.sees("║  / ", timeout=1):
        return False
    ui.keys("Escape")
    return ui.lacks("║  / ", timeout=3)


def steps(j, mux):
    ui = mux.screen
    agent = start_agent(j, mux, "one")
    there = agent.pane.pane
    j.require("the agent rests", K.rest(j, agent))
    volee = start_volee(j, mux)
    j.require("volee lists the agent", ui.sees(agent.name[:12], timeout=40))
    j.require("the keyboard reaches volee", j.wait(lambda: hears(ui), 20), ui.screen())

    # ---- Enter: in volee ----------------------------------------------------------------
    j.require("Enter opens the agent in volee", K.open_view(j, ui, agent))
    j.check("the top line of the view names the multiplexer",
            j.wait(lambda: named_on_top(ui.screen(), agent.name, mux.name), 15), ui.screen()[:400])
    j.require("i writes to it", N.write(ui, agent.name))
    j.check("volee stays in front", mux.focused() == volee, mux.focused())
    text = "Reply OK only, no tools. Tag " + mux.name
    ui.type(text)
    ui.keys("Enter")
    j.check("what is typed reaches the agent", K.submitted(j, agent, text))
    j.require("the agent answers", K.rest(j, agent))
    j.say(ui.screen())
    j.check("ctrl+q, twice, gives the list back", N.leave(ui, agent.name))
    j.check("the agent is still there, in its pane",
            agent.listed() is not None and there in mux.panes())

    # ---- p: in the multiplexer ----------------------------------------------------------
    j.check("the bottom line offers p", ui.sees("p view in " + mux.name))
    ui.keys("p")
    j.check("p shows the agent's pane", j.wait(lambda: mux.focused() == there, 10), mux.focused())
    mux.focus(volee)
    ui.keys("Escape")

    # ---- a worker launched from volee: in volee, not in a tab ----------------------------
    before = set(mux.panes())
    worker = j.prefix + "-w"
    common.new_worker(j, ui, j.sandbox.path, worker, "Reply with the single word ok. Use no tool.")
    j.check("the dialog says it opens in volee", ui.sees("opens here, in volee"))
    ui.keys("Enter")
    found = j.wait(lambda: N.find_session(j, worker, j.sandbox.path), 90, 1)
    j.require("Claude Code lists the worker", found)
    N.adopt_id(j, found)
    j.check("it opens at once inside volee", N.opened(ui, worker))
    j.check("no tab was opened", set(mux.panes()) == before, mux.panes())
    j.check("ctrl+q gives the list back", N.leave(ui, worker))
    j.check("the worker lives", N.session_alive(j, worker))

    # ---- shift+enter, then p: one tab of the multiplexer --------------------------------
    K.clear_filter(ui)
    ui.keys("/")
    ui.type(worker)
    ui.keys("Enter")
    j.require("it is offered in the multiplexer", ui.sees("p view in " + mux.name, timeout=40))
    mux.shift_enter(ui)
    made = j.wait(lambda: set(mux.panes()) - before, 20)
    j.require("shift+enter opens a tab of the multiplexer", made and len(made) == 1, made)
    tab = made.pop()
    j.check("the tab is in front", j.wait(lambda: mux.focused() == tab, 10), mux.focused())
    j.check("it shows the worker's own screen", j.wait(lambda: "❯" in mux.text(tab), 20), mux.text(tab)[-300:])
    mux.focus(volee)
    ui.keys("Escape")
    ui.keys("p")
    j.check("p goes back to the same tab", j.wait(lambda: mux.focused() == tab, 10), mux.focused())
    j.check("and opens no other", set(mux.panes()) - before == {tab}, mux.panes())
    mux.focus(volee)
    ui.keys("Escape")
    j.check("q quits", C.quits(ui))
