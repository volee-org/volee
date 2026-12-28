"""What several journeys do the same way: read the process table, `volee ls`, and fill
the dialog of `+`. Not a journey."""
import json
import os
import re
import shlex
import subprocess
import time

import nomux as N


def processes(word):
    """The full command lines of the processes that carry `word`."""
    listed = subprocess.run(["ps", "-axww", "-o", "pid=,command="], capture_output=True,
                            text=True, check=False).stdout
    return [line.strip() for line in listed.splitlines()
            if word in line and " ps " not in line and "grep" not in line]


def of_another_run(j, line):
    """Whether the process of a line of `processes` is proven to be of another run: it was given
    the socket of another volee. In doubt it is not, and a check that nothing is left counts it."""
    given = re.search(r"\bVOLEE_SOCKET=(\S+)", N.environment(line.split()[0]))
    return bool(given) and given.group(1) != j.socket


def tmux_server_pid(j):
    """The pid of the journey's private tmux server, or None."""
    done = j.tmux("display-message", "-p", "#{pid}")
    return int(done.stdout.strip()) if done.returncode == 0 and done.stdout.strip().isdigit() else None


def run_processes(j, word):
    """The command lines of the processes that carry `word` AND belong to this run: those
    whose parent chain reaches the journey's own tmux server. A session of the same name
    that the person started in their own terminal is never one of them."""
    server = tmux_server_pid(j)
    if not server:
        return []
    listed = subprocess.run(["ps", "-axww", "-o", "pid=,ppid=,command="], capture_output=True,
                            text=True, check=False).stdout
    table = {}
    for line in listed.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3 and parts[0].isdigit() and parts[1].isdigit():
            table[int(parts[0])] = (int(parts[1]), parts[2])

    def under(pid):
        seen = set()
        while pid in table and pid not in seen:
            seen.add(pid)
            pid = table[pid][0]
            if pid == server:
                return True
        return False
    return [str(pid) + " " + command for pid, (_, command) in table.items()
            if word in command and " ps " not in command and "grep" not in command
            and under(pid)]


def claude_line(word):
    """The command line of the `claude` process started with `--name word`, or None."""
    return next((p for p in processes("--name " + word)
                 if "/claude " in p and "--session-id" in p), None)


def session_id(line):
    found = re.search(r"--session-id (\S+)", line)
    return found.group(1).strip("'") if found else None


def listed(j):
    """`volee ls --json`: the agents volee lists, by name."""
    try:
        data = json.loads(j.volee("ls", "--json").stdout or "[]")
    except json.JSONDecodeError:
        return {}
    return {a.get("name"): a for a in data if isinstance(a, dict)}


def state(agent):
    """The state word of an agent of `volee ls --json`."""
    value = (agent or {}).get("state")
    if isinstance(value, dict):
        return str(value.get("state"))
    return str(value)


# The states of an agent at rest: a session of Claude Code's background is `done`.
REST = ("idle", "done")


def card(j, mission):
    """The mission, as `volee mission show --json` gives it, or {}."""
    done = j.volee("mission", "show", mission, "--json")
    try:
        return json.loads(done.stdout) if done.returncode == 0 else {}
    except json.JSONDecodeError:
        return {}


def steps(j, mission):
    """The state of each action of the mission but its release, in order."""
    return [a["state"] for a in card(j, mission).get("actions", []) if not a.get("release")]

def say_done(j, mission):
    """The person says that what its agents did not is done: work that somebody asked for and
    that has no result is not finished work, to read or to merge. A step an agent proposed and
    nobody started is left as it is: volee refuses to call it done."""
    for action in card(j, mission).get("actions", []):
        if (action["origin"] == "proposed" and action["state"] == "next"
                and not action.get("agent") and not action.get("started_by")):
            j.say("action {} was proposed and never started: left there".format(action["id"]))
            continue
        if action["state"] != "done" and not action.get("release"):
            said = j.volee("done", "Read.", "--action", "{}/{}".format(mission, action["id"]))
            j.require("the person says that action {} is done".format(action["id"]),
                      said.returncode == 0, said.stdout + said.stderr)


# These wait for the parent's next turn: they never wake it.
SILENT = ("permission", "question-to-lead")


class Rest:
    """Whether `names` rest for good: what a journey waits for before it closes a mission.

    An agent listed as idle can be woken a moment later. volee makes the report on a worker
    some 7 s after its turn, groups it with others for 5 s more, then wakes the coordinator.
    So each of `workers` must have been told about, no report must be on its way to one of
    `names`, and nothing must move for `quiet` seconds. An agent listed as working for ever,
    or a report that never arrives, fails the wait: `seen` says which."""

    def __init__(self, j, names, workers, quiet=15):
        self.j, self.names, self.workers, self.quiet = j, names, workers, quiet
        self.seen, self.same, self.since = "", None, 0

    def look(self):
        """(whether nothing is under way now, what was seen)."""
        agents = listed(self.j)
        ids = {name: (agents.get(name) or {}).get("session_id")
               for name in set(self.names) | set(self.workers)}
        try:
            with open(os.path.join(self.j.state_dir, "child-reports.json"), encoding="utf-8") as file:
                reports = json.load(file).get("reports", [])
        except (OSError, ValueError):
            reports = []
        states = {name: state(agents.get(name)) for name in self.names}
        told = {r["child"] for r in reports if r["what"] == "ended" and r["state"] == "delivered"}
        coming = [r["summary"] for r in reports if r["state"] == "waiting"
                  and r["parent"] in [ids[name] for name in self.names] and r["what"] not in SILENT]
        untold = [name for name in self.workers if not ids[name] or ids[name] not in told]
        seen = {"states": states, "reports on their way": coming, "workers not told about": untold,
                "reports": len(reports)}
        return (all(s in REST for s in states.values()) and not coming and not untold,
                seen)

    def __call__(self):
        still, self.seen = self.look()
        now = time.monotonic()
        if not still or self.seen != self.same:
            self.same, self.since = self.seen, now
        return still and now - self.since >= self.quiet


def rest_for_good(j, what, names, workers, timeout=300):
    """Requires that `names` rest for good, and says what still moved if they do not."""
    rest = Rest(j, names, workers)
    done = j.wait(rest, timeout, 1)
    j.require(what, done, rest.seen)


def to_field(ui, label):
    """Presses tab until the dialog's cursor is on the field `label`. Each tab is seen to
    land before the next one: a long text just typed can hold the drawing back, and a tab
    too many jumps over the field."""
    def at():
        return [line.split("▸ ", 1)[1].split()[:1] for line in ui.screen().splitlines()
                if "▸ " in line]
    for _ in range(12):
        if ui.sees("▸ " + label, timeout=1.5):
            return True
        before, until = at(), time.monotonic() + 10
        ui.keys("Tab")
        while at() == before and time.monotonic() < until:
            time.sleep(0.1)
    return ui.sees("▸ " + label, timeout=1.5)


def choose(j, ui, label, value):
    """Goes to the choice `label` and turns it until it shows `value`: what it starts on
    follows the words of the mission."""
    j.require("the cursor can go to " + label, to_field(ui, label))
    line = "▸ {:<12} ‹ {} ›".format(label, value)
    for _ in range(8):
        if ui.sees(line, timeout=1.5):
            return
        ui.keys("Right")
    j.require("{} is {}".format(label, value), ui.sees(line), ui.screen())


def light(j, ui, *pairs):
    """Haiku and low for each model and effort named."""
    for model, effort in pairs:
        choose(j, ui, model, "haiku")
        choose(j, ui, effort, "low")


def new_lead(j, ui, name, task):
    """Fills `space a l`, in the directory volee runs in: haiku for the lead, haiku and low
    for its workers. Returns just before the final Enter."""
    ui.keys("Space", "a", "l")
    j.require("the dialog of a lead opens", ui.sees("new lead", "its agents"))
    j.require("the cursor can go to the name", to_field(ui, "name"))
    ui.type(name)
    j.require("then to the task", to_field(ui, "first task"))
    if task:
        ui.type(task)
    choose(j, ui, "model", "haiku")
    light(j, ui, ("its agents", "their effort"))


def new_mission(j, ui, name, goal, sandbox, under_steps=1):
    """Fills `space a m`, opened with the repository of the selected agent ticked: its goal,
    put under the lead (`under_steps` right of nobody), the box of the repository unticked and
    ticked again, haiku and low for the coordinator and for its workers. Returns just before
    the final Enter."""
    ui.keys("Space", "a", "m")
    j.require("the dialog opens on what is wanted, with a coordinator",
              ui.sees("new mission", "▸ what", "a coordinator"))
    if goal:
        ui.type(goal)
    j.require("the cursor can go to the repositories", to_field(ui, "repositories"))
    base = os.path.basename(sandbox)
    j.check("the selected agent's repository is ticked", ui.sees("[x] " + base))
    ui.keys("Space")
    j.check("space unticks it", ui.sees("[ ] " + base))
    ui.keys("Space")
    j.check("and ticks it again", ui.sees("[x] " + base))
    j.require("then to the name", to_field(ui, "name"))
    ui.type(name)
    j.require("then to who it is under", to_field(ui, "under"))
    ui.keys(*["Right"] * under_steps)
    light(j, ui, ("coordinator", "effort"), ("its agents", "their effort"))


def new_worker(j, ui, sandbox, name, task):
    """Fills `space a w`, a mission that one agent does, in `sandbox`: its path typed and
    completed with tab the first time, then listed by volee; haiku and low. Returns just
    before the final Enter."""
    ui.keys("Space", "a", "w")
    j.require("the dialog opens on what is wanted", ui.sees("new mission", "▸ what", "‹ one ›"))
    ui.type(task)
    if ui.sees("path   ", timeout=2):
        j.require("the cursor can go to the path", to_field(ui, "path"))
        ui.type(sandbox[:-1])
        ui.keys("Tab")
        j.require("tab completes the path", ui.sees("path         " + sandbox + "/"))
    else:
        if ui.sees("‹ choose ›", timeout=1):
            choose(j, ui, "repository", os.path.basename(sandbox))
        j.require("the repository is the one volee lists", ui.sees("‹ " + os.path.basename(sandbox) + " ›", sandbox))
    j.require("the cursor can go to the name", to_field(ui, "name"))
    ui.type(name)
    light(j, ui, ("model", "effort"))


def launch(j, ui, name, after=None):
    """The Enter that ends the dialog of `+`. In a multiplexer or not, the agent runs in Claude
    Code's background and opens inside volee, in NORMAL; ctrl+q gives the list back. `after` runs while it
    is open. Returns the session, as Claude Code lists it."""
    if not os.path.exists(os.path.join(j.workdir, "bin", "claude-shim")):
        N.log_claude(j)
    tabs = len(j.windows())
    ui.keys("Enter")
    session = j.wait(lambda: listed_session(j, name), 90, 1)
    j.require(name + ": Claude Code lists it", session, ui.screen()[-600:])
    N.adopt_id(j, session)
    j.check(name + ": it opens inside volee, and in no tab",
            N.opened(ui, name) and len(j.windows()) == tabs)
    if after:
        after()
    j.check(name + ": ctrl+q gives the list back", N.leave(ui, name))
    return session


def listed_session(j, name):
    """The live session called `name` in Claude Code's own list, or None."""
    return next((s for s in j.claude_sessions(unfiltered=True)
                 if s.get("name") == name and s.get("pid")), None)


def pid_of(j, name):
    """The process of the session `name`, or None."""
    return (listed_session(j, name) or {}).get("pid")


def arguments(j, name):
    """The arguments the run gave `claude` for the session `name`, on one line. Only since the
    first `launch`: it is what logs them."""
    call = N.named_call(j, name)
    return "claude " + shlex.join(call) if call else None


def tab_of(j, ui, name):
    """Selects `name` and presses `p`: the tab of the multiplexer that shows it."""
    before = {pane.window for _, pane in j.windows()}
    ui.keys("Escape")
    ui.keys("/")
    ui.type(name)
    ui.keys("Enter")
    j.require("p is offered for " + name, ui.sees("p view in tmux", timeout=40))
    ui.keys("p")
    pane = j.wait(lambda: next((p for _, p in j.windows() if p.window not in before), None), 20)
    j.require("p opens a tab on " + name, pane, [n for n, _ in j.windows()])
    j.require("which shows it", pane.sees("❯", timeout=30), pane.screen()[-300:])
    ui.keys("Escape")
    ui.keys("Escape")
    return pane


def closes(agent):
    """The Bash calls of an agent that run `volee mission close`, with what came back."""
    return [c for c in agent.tool_calls("Bash")
            if "mission close" in c["input"].get("command", "")]


def unfold(ui):
    """Unfolds every folded group of the Worktrees view on the screen."""
    if "▹" not in ui.screen():
        return
    ui.keys("g")
    for _ in range(40):
        if "→ unfold" in ui.screen():
            ui.keys("Right")
        elif "▹" not in ui.screen():
            return
        else:
            ui.keys("j")
