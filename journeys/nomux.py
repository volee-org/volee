"""What the no-multiplexer journeys share: volee in a terminal that is in no multiplexer,
what it started (the arguments of every `claude` it ran), and the way to find a session of
Claude Code that volee opened inside itself. Not a journey.

The harness drives volee in a private tmux server, and tmux gives every pane `TMUX` and
`TMUX_PANE`. volee takes itself to be in tmux when it has both (`volee-mux`, `current`), so
`interface()` here removes them, and writes the environment its shell has to a file, which
the journey reads: the proof that volee had no multiplexer variable at all. The parent
processes do not matter: they are used to find the pane of another session, never to say
where volee itself runs.

The words of the screens that are new in this version are named below, in one place.
"""
import json
import os
import re
import shlex
import stat
import subprocess
import time

import journey as J

# ---- what volee says (kept in step with the code) -----------------------------------------

# What the old version said to a person with no multiplexer: it must never come back.
OLD_REFUSAL = "No multiplexer here"
# What the step 4 screen said when the session opened in a tab of the multiplexer.
OLD_TAB_WORDS = "a new tmux tab"
# Step 4 with no multiplexer, and with tmux.
STEP4_HERE = "opens a session here, in volee"
STEP4_TMUX = "in a new tmux tab"
# Step "your AI is working", where ctrl+q comes back to.
SETUP_BACK = ("your AI is working", "started in Claude Code's background",
              "To attach in another terminal")
# The dialog of `+` says where the worker opens.
WILL_RUN_HERE = "opens here, in volee: a Claude background session"
# A conversation: the line at the foot starts with its mode, and its title names the agent.
MODES = ("NORMAL", "INSERT")
FOOT = re.compile(r"(?:^|[│┃]) *(NORMAL|INSERT)(?::| {2,})")
# The key that goes from INSERT to NORMAL, then gives the list back (`view.back`).
BACK = "ctrl+q"

# The names of the variables that say "a multiplexer is here".
MUX_EXACT = ("TMUX", "TMUX_PANE")
MUX_PREFIXES = ("REX_", "HERDR_", "TUIOS_", "ZELLIJ")


def mode(ui, name=""):
    """The mode of the conversation open in volee, `NORMAL` or `INSERT`, or None: with a
    `name`, None too when it is the one of another agent. The title is on the first rows, in a
    window or on the whole screen; the words of the foot give way to the red badge, not the mode,
    and `NORMAL: that key went to nobody` is still the mode."""
    lines = [line for line in ui.screen().splitlines() if line.strip()]
    if getattr(ui, "framed", False):
        # A multiplexer draws its own lines around volee's: the foot is one of the last.
        foot = next((found for found in map(FOOT.search, reversed(lines[-4:])) if found), None)
        return foot[1] if foot and any(name in line for line in lines[:8]) else None
    first = (lines[-1].split() or [""])[0].rstrip(":") if lines else ""
    there = any(name in line for line in lines[:4])
    return first if first in MODES and there else None


def opened(ui, name, timeout=60):
    """Whether the conversation of agent `name` is open in volee, to read it: no key goes to
    the agent."""
    return bool(ui.journey.wait(lambda: mode(ui, name) == "NORMAL", timeout, 0.3))


def write(ui, name=""):
    """`i`, as a person presses it: once the conversation is there (volee drops a key for half a
    second after it opened by itself), then every key goes to the agent."""
    time.sleep(0.7)
    ui.keys("i")
    return bool(ui.journey.wait(lambda: mode(ui, name) == "INSERT", 5, 0.2))


def closed(ui, name="", timeout=20):
    """Whether it has been left."""
    return bool(ui.journey.wait(lambda: mode(ui, name) is None, timeout, 0.3))


def leave(ui, name=""):
    """`ctrl+q`: from INSERT to NORMAL, then once more to close. Whether each did it."""
    if mode(ui) == "INSERT":
        ui.keys(BACK)
        if not ui.journey.wait(lambda: mode(ui) == "NORMAL", 5, 0.2):
            return False
    ui.keys(BACK)
    return closed(ui, name)


def mux_variables(names):
    """The names, among `names`, that belong to a multiplexer."""
    return sorted(name for name in names
                  if name in MUX_EXACT or name.startswith(MUX_PREFIXES))


# ---- volee in a terminal that is in no multiplexer ------------------------------------------

def interface(j, cwd=None, cols=200, rows=40, args=()):
    """`volee` in a window of the journey's tmux server, with no multiplexer variable. The
    shell writes its environment to `<workdir>/volee-env.txt` before it starts volee, which
    inherits it. Returns the pane."""
    envfile = os.path.join(j.workdir, "volee-env.txt")
    # Only the NAMES are written: no value of the environment ever reaches a file.
    script = 'env | cut -d= -f1 > "$1"; shift; "$0" "$@"; echo "volee-ended $?"; exec sleep 600'
    return j.window(["env", "-u", "TMUX", "-u", "TMUX_PANE", "sh", "-c", script, j.command,
                     envfile, *args], cwd=cwd, cols=cols, rows=rows, name="volee")


def environment_names(j):
    """The names of the variables volee's terminal had, as the shell wrote them."""
    text = J.read_text(os.path.join(j.workdir, "volee-env.txt")) or ""
    return [line.strip() for line in text.splitlines()
            if re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", line.strip())]


def check_no_multiplexer(j):
    """The proof that volee believes it runs in no multiplexer: its environment."""
    names = j.wait(lambda: environment_names(j), 10) or []
    j.check("volee's process has no multiplexer variable (REX_*, TMUX, TMUX_PANE, HERDR_*, "
            "ZELLIJ*)", bool(names) and not mux_variables(names),
            "no variable" if names else "no environment was recorded")
    j.check("and its environment is otherwise a normal one (HOME, PATH, VOLEE_CONFIG_DIR)",
            all(name in names for name in ("HOME", "PATH", "VOLEE_CONFIG_DIR")), names[:8])


# ---- what volee runs --------------------------------------------------------------------------

def log_claude(j):
    """Puts a logger in front of the journey's `claude` shim: every call is written, as a
    JSON list of its arguments, to `<workdir>/claude-argv.log`, then runs as before. What
    volee gives its sessions is then read, not guessed from a process table."""
    shim = os.path.join(j.workdir, "bin", "claude")
    behind = shim + "-shim"
    os.rename(shim, behind)
    log = os.path.join(j.workdir, "claude-argv.log")
    J.write_text(shim, "#!/usr/bin/env python3\nimport json, os, sys\n"
                 "with open({log!r}, 'a') as file:\n"
                 "    file.write(json.dumps(sys.argv[1:]) + '\\n')\n"
                 "os.execv({behind!r}, [{behind!r}] + sys.argv[1:])\n"
                 .format(log=log, behind=behind))
    os.chmod(shim, os.stat(shim).st_mode | stat.S_IXUSR)
    return log


def claude_calls(j):
    """Every call of `claude` the journey's volee made, oldest first, as lists of arguments."""
    text = J.read_text(os.path.join(j.workdir, "claude-argv.log")) or ""
    calls = []
    for line in text.splitlines():
        try:
            calls.append(json.loads(line))
        except json.JSONDecodeError:
            pass
    return calls


def named_call(j, name):
    """The last call of `claude` that gave a session this `--name`, or None."""
    found = [call for call in claude_calls(j) if "--name" in call
             and call[call.index("--name") + 1:call.index("--name") + 2] == [name]]
    return found[-1] if found else None


def show_arguments(call):
    """The arguments of a call, on one line, for a failure message."""
    return shlex.join(call)[:300] if call else None


# ---- the sessions of Claude Code --------------------------------------------------------------

def background_sessions(j):
    """Every session `claude agents --json --all` lists, whoever started it: the account
    is the machine's, so a journey keeps only the one it names (by name and folder)."""
    done = j.run([j.claude_program, "agents", "--json", "--all"], env=dict(j.env, VJ_UNFILTERED="1"))
    try:
        data = json.loads(done.stdout or "[]")
    except json.JSONDecodeError:
        return []
    return data if isinstance(data, list) else []


def session_ids(j):
    """The ids of every session Claude Code lists now: take them before a step starts a
    session, and pass them to `find_session` as `exclude`, so that a session of the same name
    left by an earlier run is never taken for the new one."""
    return {s.get("sessionId") for s in background_sessions(j)}


def find_session(j, name, folder, exclude=()):
    """The newest session called `name` that works in `folder` or in a worktree of it and is
    not among the ids `exclude`, or None."""
    root = os.path.realpath(folder)
    found = [s for s in background_sessions(j)
             if s.get("name") == name and s.get("sessionId") not in exclude
             and (os.path.realpath(s.get("cwd") or "/") == root
                  or os.path.realpath(s.get("cwd") or "/").startswith(root + os.sep))]
    return max(found, key=lambda s: s.get("startedAt") or 0) if found else None


def first_start(j):
    """The empty folder of volee's own in which the session of the guided start runs. It is
    in the run's directory, which the harness trusted: `never_trusted` is the journey that
    has to answer Claude Code's question there."""
    return os.path.join(j.state_dir, "first-start")


def setup_session(j, exclude=()):
    """The session of the guided start: in volee's own folder, or where volee was typed for a
    volee that has none (before 0.31.0)."""
    return find_session(j, "volee setup", first_start(j), exclude) or find_session(
        j, "volee setup", os.path.join(j.home, *PROJECT), exclude)


PROJECT = ("Developer", "beta")


def project(j):
    """The one project of the run's home, for a guided start to find where a person has theirs:
    under `~`. The home of the person is closed, and so has none. It is trusted as the sandbox is: a
    repository does not inherit it. `never_trusted` is the journey of a folder that is not."""
    path = j.scratch_repository(os.path.join("home", *PROJECT))
    J.write_claude_json(j.claude_config, [path])
    return path


def adopt_id(j, session):
    """Tells the harness the session is the journey's, so that it lists it, ends it at the
    end, and never reads another one."""
    if session["sessionId"] not in j.ids:
        j.ids.append(session["sessionId"])
        j._write_allowed()


def session_alive(j, name):
    """Whether Claude Code lists the journey's session `name` with a live process."""
    session = next((s for s in j.claude_sessions() if s.get("name") == name), None)
    return bool(session) and bool(session.get("pid")) and J.alive(session["pid"])


def resting(j, name, timeout=180):
    """Waits until Claude Code lists the journey's session `name` as idle."""
    return bool(j.wait(lambda: next((s for s in j.claude_sessions() if s.get("name") == name
                                     and s.get("status") == "idle"), None), timeout, 1))


# ---- the terminal volee holds -------------------------------------------------------------------

def process_table():
    """pid -> (ppid, command) of every process."""
    listed = subprocess.run(["ps", "-axww", "-o", "pid=,ppid=,command="], capture_output=True,
                            text=True, check=False).stdout
    table = {}
    for line in listed.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3 and parts[0].isdigit() and parts[1].isdigit():
            table[int(parts[0])] = (int(parts[1]), parts[2])
    return table


def ancestors(table, pid):
    """The pids above `pid`, nearest first."""
    found = []
    while pid in table and table[pid][0] > 1 and table[pid][0] not in found:
        pid = table[pid][0]
        found.append(pid)
    return found


def attach_processes(session):
    """The `claude attach` processes for `session` (a Claude Code listing entry), as
    (pid, command) pairs: whoever holds the terminal that shows it."""
    short = (session.get("id") or session["sessionId"])[:8]
    return [(pid, command) for pid, (_, command) in process_table().items()
            if re.search(r"\bclaude\b.* attach .*" + re.escape(short), command)]


def volee_pid(j):
    """The pid of the interface under test: the process that runs the journey's binary
    with no argument."""
    # Other runs of a gate go on at the same time with the same binary: the interface of
    # this run is the one whose environment holds this run's socket.
    runs = [pid for pid, (_, command) in process_table().items()
            if command.split() == [j.binary]]
    mine = [pid for pid in runs if "VOLEE_SOCKET=" + j.socket in environment(pid)]
    return mine[0] if mine else None


def environment(pid):
    """The environment `ps` shows after a process's command line, as one string."""
    done = subprocess.run(["ps", "-wwE", "-o", "command=", "-p", str(pid)],
                          capture_output=True, text=True, check=False)
    return done.stdout


def held_by_volee(j, session):
    """Whether a `claude attach` of the session runs under the interface's process: volee
    holds the terminal, not a multiplexer."""
    table = process_table()
    top = volee_pid(j)
    return bool(top) and any(top in ancestors(table, pid)
                             for pid, _ in attach_processes(session))


def attached_size(j, session):
    """(columns, rows) of the terminal volee holds for `claude attach`, or None. Asked of that
    terminal by its name, never read on volee's screen."""
    table, top = process_table(), volee_pid(j)
    for pid, _ in attach_processes(session):
        if not top or top not in ancestors(table, pid):
            continue
        name = subprocess.run(["ps", "-o", "tty=", "-p", str(pid)], capture_output=True,
                              text=True, check=False).stdout.strip()
        try:
            terminal = os.open("/dev/" + name, os.O_RDONLY | os.O_NOCTTY | os.O_NONBLOCK)
        except OSError:
            continue
        try:
            return tuple(os.get_terminal_size(terminal))
        except OSError:
            continue
        finally:
            os.close(terminal)
    return None


def attach_report(j, session):
    """For a failure message: the interface's pid, and every process that mentions `attach`
    with its parent."""
    table = process_table()
    rows = ["{} <- {}: {}".format(pid, parent, command[:110])
            for pid, (parent, command) in table.items() if " attach" in command]
    return {"volee": volee_pid(j), "attach": rows[:6], "wanted": (session.get("id") or "")[:8]}


def check_run_daemon(j):
    """After a `--bg` of the run: Claude Code's background daemon is the run's own, keyed by
    the run's configuration directory, and not the one of the person's account."""
    made = j.wait(lambda: j.daemon_sockets(), 20)
    j.check("the run's own background daemon exists, keyed by the run's directory "
            "(/tmp/cc-daemon-<uid>/<key>)", bool(made), j.daemon_keys())
    j.check("and it is not the person's: the key is not the one of ~/.claude",
            J.REAL_DAEMON_KEY not in j.daemon_keys())


# ---- the end of the setup session: its last message, read in the transcript ----------------

NEXT_STEPS = {  # path -> (words the last message must contain, words of the other paths' steps)
    "volee": (("ctrl+q",), ("/exit", "tmux")),
    "here": (("/exit",), ("ctrl+q", "tmux")),
    "tab": (("tmux", "volee"), ("ctrl+q", "/exit")),
}
ASKS = ("tell me when", "tell me once", "tell me if you are done", "let me know when", "let me know once", "let me know if", "confirm when")


def last_assistant_text(agent):
    """The text of the last assistant message of the transcript that has some, or None."""
    last = None
    for entry in agent.transcript():
        if entry.get("type") != "assistant":
            continue
        content = (entry.get("message") or {}).get("content")
        text = "\n".join(block.get("text", "") for block in content
                         if isinstance(block, dict) and block.get("type") == "text") \
            if isinstance(content, list) else (content if isinstance(content, str) else "")
        if text.strip():
            last = text
    return last


def check_end(j, agent, path):
    """The session says it is done and ends with the step of its own path: read in the
    transcript, never on the screen."""
    must, must_not = NEXT_STEPS[path]
    text = j.wait(lambda: last_assistant_text(agent), 60, 2) or ""
    low = text.lower()
    last_line = next((line for line in reversed(text.splitlines()) if line.strip()), "")
    j.say("last message of the setup session ({} path), final line: {}".format(path, last_line.strip()[:200]))
    j.check("{}: the last assistant message has the step of its path ({})".format(path, " + ".join(must)),
            all(word in low for word in must), last_line.strip()[:200])
    j.check("{}: and the step is its last line".format(path), all(word in last_line.lower() for word in must),
            last_line.strip()[:200])
    j.check("{}: it has none of the other paths' steps ({})".format(path, ", ".join(must_not)),
            not any(word in low for word in must_not), [w for w in must_not if w in low])
    j.check("{}: it does not ask to be told when it is done".format(path),
            not any(phrase in low for phrase in ASKS), [p for p in ASKS if p in low])
    return text


def to_end(j, ui, timeout=30):
    """After the Enter that validates the projects: the `your sessions` step, skipped with Esc
    (nothing is created: no lead, no role), then the `you're set` screen. True when the end
    screen shows."""
    ui.sees("your sessions", timeout=timeout)
    if "your sessions" in ui.screen():
        time.sleep(3)  # The screen reads the machine again before it takes keys.
        ui.keys("Escape")
    done = ui.sees("you're set", timeout=timeout)
    if not done:
        ui.show("after the sessions step (no end screen)")
    return done
