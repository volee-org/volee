"""What the live-view journeys share: agents in a tmux window or in a Rex session,
volee in either, a few more keys, a paste, and the way to open an agent from the list.

Nothing here is a journey. `journey.py` stays as it is: the extra keys are added to its
tables, and the Rex agent is made the way `Journey.agent` makes a tmux one.
"""
import json
import os
import stat
import time
import uuid

import journey as J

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


def start_agent(j, label, rex=False, shell=False, **options):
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
    if rex:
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
    pairs = ["{}={}".format(key, j.env[key]) for key in ("PATH", "SHELL", "TERM", "LANG")]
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


def open_view(j, ui, agent):
    """Selects the agent in the list, by filter, and opens its live view with Enter."""
    ui.keys("Escape")  # clears a filter kept by an earlier view
    ui.keys("/")
    ui.type(agent.name)
    ui.keys("Enter")
    ui.keys("Enter")
    return ui.sees("keys go to " + agent.name, timeout=20)


def submitted(j, agent, text, timeout=30):
    """Whether `text` reaches the agent as a turn, in its transcript."""
    return bool(j.wait(lambda: text in agent.prompts(), timeout))


def tmux_window_size(j, pane, cols, rows):
    j.tmux("resize-window", "-t", pane.window, "-x", str(cols), "-y", str(rows))
