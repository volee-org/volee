"""What the live-view journeys share: agents in a tmux window or in a Rex session,
volee in either, a few more keys, a paste, and the way to open an agent from the list.

Nothing here is a journey. `journey.py` stays as it is: the extra keys are added to its
tables, and the Rex agent is made the way `Journey.agent` makes a tmux one.
"""
import fcntl
import json
import os
import pty
import signal
import stat
import struct
import subprocess
import termios
import time
import uuid

import journey as J
import nomux as N
import ours

# Keys the harness does not name. A single character, or a name tmux or Rex knows as it
# is, needs no entry.
J.TMUX_KEYS.update({"shift+Tab": "BTab", "ctrl+g": "C-g", "ctrl+j": "C-j"})
J.REX_KEYS.update({"shift+Tab": "shift+tab", "ctrl+Space": "ctrl+space"})

BEGIN, END = "\x1b[200~", "\x1b[201~"

# An editor for Claude Code's `ctrl+g`: it puts the terminal in raw mode, says it is
# there, writes every byte it receives (in hex) until it gets `q`, and leaves the file as
# it was, so that Claude Code takes nothing back. What reaches the agent as keys is read
# from what it writes.
EDITOR = r'''#!/usr/bin/env python3
import os, select, termios, time, tty
base = {base!r}
fd = os.open("/dev/tty", os.O_RDWR)
old = termios.tcgetattr(fd)
tty.setraw(fd)
open(base + ".started", "w").close()
got, end = b"", time.time() + 60
while time.time() < end and b"q" not in got:
    if select.select([fd], [], [], 0.2)[0]:
        got += os.read(fd, 64)
termios.tcsetattr(fd, termios.TCSADRAIN, old)
open(base + ".bytes", "w").write(got.hex())
'''


def make_editor(j, name):
    """An editor for the agent, as (command, base path of what it writes)."""
    base = os.path.join(j.workdir, name)
    path = os.path.join(j.workdir, "bin", name + "-editor")
    J.write_text(path, EDITOR.format(base=base))
    os.chmod(path, os.stat(path).st_mode | stat.S_IXUSR)
    return path, base


def paste(pane, text, pause=0.6):
    """Sends `text` as one bracketed paste, as a terminal does."""
    if isinstance(pane, J.TmuxPane):
        pane.journey.tmux("set-buffer", "-b", "vjpaste", "--", text)
        pane.journey.tmux("paste-buffer", "-p", "-d", "-b", "vjpaste", "-t", pane.window)
        time.sleep(pause)
    else:
        pane.type(BEGIN + text + END, pause=pause)


def claude_command(j, name, session_id, mode="manual", prompt=None, worktree=None,
                   allow=None, editor=None):
    """The command that starts a Claude Code session of the journey (the shim of the
    journey is first on the PATH), as `Journey.agent` does it."""
    command = ["claude", "--model", j.model, "--name", name, "--session-id", session_id,
               "--permission-mode", mode, "--setting-sources", "project,local",
               "--settings", j.hook_settings()]
    if worktree:
        command += ["--worktree", worktree]
    if allow:
        command += ["--allowedTools", allow]
    if prompt:
        command += ["--", prompt]
    if editor:
        command = ["/usr/bin/env", "EDITOR=" + editor, "VISUAL=" + editor] + command
    return command


def start_agent(j, label, rex=False, shell=False, into=None, **options):
    """A real Claude Code session in the sandbox, in a tmux window or in a Rex session of
    its own, named `<prefix>-<label>`. With `shell`, a shell stays in the pane when
    Claude Code leaves it."""
    name = j.prefix + "-" + label
    session_id = str(uuid.uuid4())
    j.ids.append(session_id)
    j._write_allowed()
    command = claude_command(j, name, session_id, **options)
    if shell:
        command = ["sh", "-c", '"$@"; exec sh', "sh", *command]
    if rex and into is not None:
        pane = rex_beside(j, into, command, cwd=j.sandbox.path)
    elif rex:
        pane = rex_session(j, "agent-" + label, command, cwd=j.sandbox.path)
    else:
        pane = j.window(command, name=label)
    agent = J.Agent(j, name, session_id, pane)
    j.agents.append(agent)
    if not j.wait(agent.listed, 60, 1):
        pane.show("the session that did not start")
        raise RuntimeError("claude did not list the session " + name)
    return agent


def rex_session(j, what, command, cwd=None):
    """A Rex session `rc-test-journey-<id>-<what>` running `command`, and its pane."""
    label = "rc-test-journey-" + j.id + "-" + what
    pairs = ["{}={}".format(key, j.env[key]) for key in ("PATH", "SHELL", "TERM", "LANG", "HOME", "CLAUDE_CONFIG_DIR")]
    done = j.run(["rex", "new", label, "--json", "--cwd", cwd or j.workdir, "--",
                  "/usr/bin/env", *pairs, *command], env=j.person)
    if done.returncode != 0:
        raise RuntimeError("rex: " + done.stderr.strip())
    made = json.loads(done.stdout)
    j.rex_sessions.append(made["session_id"])
    pane = J.RexPane(j, made["session_id"], made["initial_windows"][0]["block_ids"][0])
    j.panes.append((label, pane))
    return pane


def link_rex(j):
    """Lets the volee of the journey find Rex: it looks under its home, which is the
    journey's. The links lead to the machine's Rex app, its binary and its socket, which
    volee only reads."""
    for relative in ("Applications", "Library/Application Support/com.superlogical.rex",
                     "Library/Application Support/rex"):
        link = os.path.join(j.home, relative)
        if not os.path.lexists(link):
            os.makedirs(os.path.dirname(link), exist_ok=True)
            os.symlink(os.path.join(J.REAL_HOME, relative), link)


def rex_beside(j, pane, command, cwd=None):
    """A new block of `pane`'s Rex session, beside it and not focused, running `command`."""
    pairs = ["{}={}".format(key, j.env[key]) for key in ("PATH", "SHELL", "TERM", "LANG", "HOME", "CLAUDE_CONFIG_DIR")]
    done = j.run(["rex", "split", "-s", pane.session, "-b", pane.block, "--split=right",
                  "--focus=false", "--json", "--cwd", cwd or j.workdir, "--",
                  "/usr/bin/env", *pairs, *command], env=j.person)
    if done.returncode != 0:
        raise RuntimeError("rex: " + done.stderr.strip())
    return J.RexPane(j, pane.session, json.loads(done.stdout)["block_ids"][0])


def rex_focused(j, session):
    """The block that has the focus in the first window of the Rex session."""
    done = j.run(["rex", "window", "ls", "-s", session, "--json"], env=j.person)
    try:
        return json.loads(done.stdout)["windows"][0]["focused_block_id"]
    except (ValueError, KeyError, IndexError):
        return None


def rex_app_shows(j, session):
    """Whether a connected Rex app client lists `session` among the sessions it shows, as
    volee asks it before telling Rex to show a session."""
    done = j.run(["rex", "client", "ls", "--json"], env=j.person)
    try:
        clients = json.loads(done.stdout)["clients"]
    except (ValueError, KeyError):
        return None
    for client in clients:
        if (client.get("info") or {}).get("kind") == "app" \
                and client.get("connection_state") == "connected":
            ids = client.get("session_ids")
            if ids is None or session in ids:
                return True
    return False


class Client:
    """A tmux client attached to the journey's private server, on a pty of its own: what
    `p` switches. Without one the server has nothing to switch."""

    def __init__(self, j, cols=200, rows=50):
        self.journey = j
        master, slave = pty.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
        self.master = master
        self.process = subprocess.Popen(
            ["tmux", "-L", j.tmux_name, "-f", "/dev/null", "attach", "-t", "j"],
            stdin=slave, stdout=slave, stderr=slave, env=j.env, close_fds=True)
        os.close(slave)
        j.wait(self.window, 10)

    def window(self):
        """The window the client shows, as tmux says it."""
        listed = self.journey.tmux("list-clients", "-F", "#{window_id}").stdout.split()
        return listed[0] if listed else None

    def show(self, pane):
        self.journey.tmux("select-window", "-t", pane.window)

    def close(self):
        ours.send(self.process, signal.SIGKILL)
        self.process.wait()
        os.close(self.master)


def start_ui(j, rex=False, *args):
    """volee, in a tmux window or in a Rex session."""
    link_rex(j)
    return j.rex_interface(*args) if rex else j.interface(*args)


def rest(j, agent, timeout=120):
    """Waits until the agent has finished its turn."""
    return bool(j.wait(agent.resting, timeout, 1))


def working(agent):
    """Whether Claude Code lists the agent as at work."""
    session = agent.listed()
    return bool(session) and session.get("status") not in ("idle", None, "")


def clear_filter(ui):
    """Clears the filter an earlier look left. esc does, on the tree and on the list: the first
    one may close what volee said last."""
    ui.keys("Escape", "Escape")


def open_view(j, ui, agent):
    """Selects the agent in the list, by filter, and opens its conversation with Enter: in
    NORMAL, where no key goes to the agent."""
    clear_filter(ui)
    ui.keys("/")
    ui.type(agent.name)
    ui.keys("Enter")
    ui.keys("Enter")
    return N.opened(ui, agent.name, 20)


def talk_to(j, ui, agent):
    """The same, then `i`: every key goes to the agent."""
    return open_view(j, ui, agent) and N.write(ui, agent.name)


def submitted(j, agent, text, timeout=30):
    """Whether `text` reaches the agent as a turn, in its transcript."""
    return bool(j.wait(lambda: text in agent.prompts(), timeout))


def tmux_window_size(j, pane, cols, rows):
    j.tmux("resize-window", "-t", pane.window, "-x", str(cols), "-y", str(rows))
