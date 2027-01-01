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


# ---- the one screen, and the windows over it --------------------------------------

# The key of each window: it opens it, and closes it when it is open.
WINDOWS = {"Messages": "M", "To review": "R", "Journal": "J", "Worktrees": "W"}


def window(ui):
    """The window that is open over the tree or the list, or None: by its frame, which stays
    on the screen under the smaller windows that open over it."""
    found = re.search(r"╔═ ({}) ═".format("|".join(WINDOWS)), ui.screen())
    return found.group(1) if found else None


def foot(ui):
    """The first word of the bottom line, which says what has the keys: TREE, LIST, SEE, DEMO..."""
    lines = [line for line in ui.screen().splitlines() if line.strip()]
    if not getattr(ui, "framed", False):
        return (lines[-1].split() or [""])[0] if lines else ""
    # A multiplexer draws its own lines and columns around volee's: the bottom line is one of the
    # last, after a side.
    found = (re.search(r"(?:^|[│┃]) *([A-Z]{3,}) {2,}", line) for line in reversed(lines[-4:]))
    return next((one[1] for one in found if one), "")


def shape(ui):
    """`tree` or `list` when nothing is over it, else None: the bottom line says which. The demo
    says its own name there: the list is then told by the title of its columns."""
    said, screen = foot(ui), ui.screen()
    if said in ("TREE", "LIST"):
        return said.lower()
    if said == "DEMO" and window(ui) is None and "Tree  List" in screen:
        return "list" if re.search(r"┃ +NAME +STATE", screen) else "tree"
    return None


def up(ui, timeout=15):
    """Whether volee is on the screen, on its tree or its list, with nothing over it."""
    return bool(ui.journey.wait(lambda: shape(ui), timeout))


def past_language(ui):
    """The guided start asks the language of the AI once, before the colors. Passes that
    step when it is there: the guess stays a guess. Says whether it was there."""
    if ui.sees("the language of the AI · asked once", timeout=3):
        ui.keys("Escape")
        return True
    return False


def joined(ui, timeout=30):
    """Whether volee is up and its daemon answers: the top line then says who waits, or that no
    session is open, and no longer that it is connecting."""
    return bool(ui.journey.wait(lambda: re.search(
        r"^ VOLEE +(no session open|✓ |◉ )", ui.screen(), re.M)
        and "daemon unreachable" not in ui.screen(), timeout))


def _until(ui, what, there, timeout):
    if not ui.journey.wait(there, timeout):
        ui.journey.require(what, False, ui.screen())


def told(ui):
    """Whether the word volee says once an act is over is on the screen: `esc close`."""
    return foot(ui) == "SEE"


def report(ui):
    """The lines of what volee says once an act is over, in the window that waits for esc, or []."""
    lines = ui.screen().splitlines()
    for at in range(len(lines) - 1, -1, -1):
        where = lines[at].find("esc close")
        side = lines[at].rfind("║", 0, where) if where >= 0 else -1
        top = next((up for up in range(at - 1, -1, -1) if lines[up][side:side + 1] == "╔"), None)
        if side < 0 or top is None:
            continue

        def words(line):
            end = line.find("║", side + 1)
            return line[side + 1:end if end > 0 else len(line)].strip()
        return [words(line) for line in lines[top + 1:at] if line[side:side + 1] == "║" and words(line)]
    return []


# How long the screen has not moved when a report is read and closed: volee drops a key typed
# right after a sudden change of the screen, on purpose.
READ = 0.6


def _held(ui, there, timeout):
    """Waits for `there`, and holds when volee says meanwhile what an act did. Such a report comes
    when the act is over, which may be after the next key of the journey; it has the keys and
    covers what is waited for. A person reads it and closes it: so does this, once the screen is
    still, and the journey says which report it closed, by its first line. Returns `there` when it
    came, `closed` right after a report was closed (the key of the caller may have gone to it:
    the caller looks again), None when the time is over."""
    end = time.monotonic() + timeout
    while True:
        ui.journey.wait(lambda: there() or told(ui), max(0, end - time.monotonic()))
        if there():
            return "there"
        if not told(ui):
            return None
        ui.still(quiet=READ, timeout=max(READ, min(5, end - time.monotonic())))
        if not told(ui):
            continue
        lines = report(ui)
        ui.journey.say("closed a report that came over the screen, to go on: {}".format(
            lines[0] if lines else "(its words could not be read)"))
        ui.keys("Escape")
        ui.journey.wait(lambda: not told(ui), 5)
        return "closed"


def _reach(ui, what, there, timeout, key=None, press=lambda: True):
    """Waits for `there` within `timeout`, closing the reports that come over it (`_held`); the
    journey ends if it does not come. With `key`, presses it first, and again after a report that
    may have taken it, as long as `press()` says it is still to press."""
    end = time.monotonic() + timeout
    while not there():
        if told(ui):
            _held(ui, there, max(0, end - time.monotonic()))
            continue
        if key and press():
            ui.keys(key)
        if _held(ui, there, max(0, end - time.monotonic())) != "closed" or time.monotonic() >= end:
            break
    if not there():
        ui.journey.require(what, False, ui.screen())


def show(ui, name, timeout=15):
    """Opens a window by its key, unless it is open, and waits until it is there with nothing
    over it. The journey ends if it does not come: nothing after it would mean anything."""
    _reach(ui, "{} opens {}".format(WINDOWS[name], name),
           lambda: window(ui) == name and not told(ui), timeout,
           key=WINDOWS[name], press=lambda: window(ui) != name)


def back(ui, timeout=15):
    """Closes the window that is open, if one is, and waits for what is under it."""
    name = window(ui)
    if name:
        _reach(ui, "{} closes {}".format(WINDOWS[name], name), lambda: window(ui) is None, timeout,
               key=WINDOWS[name], press=lambda: window(ui) == name)


def again(ui, name, timeout=15):
    """Opens a window anew: what it lists is read when it opens."""
    back(ui, timeout)
    show(ui, name, timeout)


def _turn(ui, wanted, timeout):
    back(ui, timeout)
    # What volee says of an act may come after the esc of the journey, and after its v too: a
    # person reads it, and closes it (`_held`).
    _reach(ui, "the tree or the list is on the screen", lambda: bool(shape(ui)), timeout)
    _reach(ui, "v gives the " + wanted, lambda: shape(ui) == wanted, timeout,
           key="v", press=lambda: shape(ui) not in (None, wanted))


def clock(ui, what, timeout=60):
    """Says in the output how long after now what volee says of an act came on the screen:
    `what` is the key just typed. The seconds, or None when nothing came. Nothing is judged."""
    typed = time.monotonic()
    came = ui.journey.wait(lambda: told(ui), timeout, 0.1)
    seconds = time.monotonic() - typed
    ui.journey.say("clock: {}: {}".format(what, "its report was on the screen {:.1f} s later".format(seconds)
                                          if came else "no report in {:.0f} s".format(seconds)))
    return seconds if came else None


def to_tree(ui, timeout=15):
    """The tree, with no window over it."""
    _turn(ui, "tree", timeout)


def to_list(ui, timeout=15):
    """The list, with no window over it: one line for each agent."""
    _turn(ui, "list", timeout)


def _between(ui, side):
    """What is between the first and the last `side` of each line: a card has sides too."""
    return [line[line.index(side) + 1:line.rindex(side)]
            for line in ui.screen().splitlines() if line.count(side) >= 2]


def view(ui):
    """What the tree or the list shows, line by line, without the rail and what is under it."""
    return _between(ui, "┃")


def on_view(ui, text):
    """The column and the row where `text` starts in the tree or the list, for the mouse: the
    rail and the panel under it name the same agents. Or None."""
    for y, line in enumerate(ui.screen().splitlines()):
        side = line.find("┃")
        if side >= 0 and line.find(text, side) >= 0:
            return line.find(text, side), y
    return None


def inside(ui):
    """What the window that is open shows, line by line, without its frame."""
    return _between(ui, "║")


def selected(ui):
    """The name on the row the cursor is on in the list, cut as it is there, or ''."""
    for line in view(ui):
        if line.startswith(("▸", "▌")):
            # Who is under another has a branch of the tree before its name.
            return next((word for word in line[1:].split() if len(word) > 1 and word.strip("╰├─│▾▸")), "")
    return ""


def about(ui):
    """The name of the agent the panel under the rail is about, or ''. From 100 columns."""
    for line in ui.screen().splitlines():
        found = re.match(r"╭─ (\S+) ─", line)
        if found and found.group(1) != "RAIL":
            return found.group(1)
    return ""


def panel(ui, label):
    """What the panel under the rail says after `label` of the selected agent (`role`, `mission`), cut
    as it is there, or ''."""
    for line in ui.screen().splitlines():
        found = re.match(r"│ {}\s+(.*?)\s*│".format(re.escape(label)), line)
        if found:
            return found.group(1)
    return ""


def find(ui, name, timeout=15):
    """Finds the agent `name` with the filter of the list, and selects it. Whether it is the
    one selected: the filter also keeps who is above it, and stays until esc. A report that came
    over the list meanwhile took the keys: it is closed, said, and the search is made once more."""
    found = _find(ui, name, timeout)
    if not found and told(ui):
        _held(ui, lambda: False, 5)
        found = _find(ui, name, timeout)
    return found


def _find(ui, name, timeout):
    to_list(ui, timeout)
    ui.keys("Escape", "/")
    ui.type(name)
    ui.keys("Enter")

    def there():
        on = selected(ui)
        return on == name or (on.endswith("…") and name.startswith(on[:-1]))
    if ui.journey.wait(there, 3):
        return True
    ui.keys("g")
    end = time.monotonic() + timeout
    while not there() and time.monotonic() < end:
        ui.keys("Down")
    return there()


def keeps_practice(ui):
    """The step of the guided start after the colors, asked once: what volee does of good practice
    by itself (ADR 0079). Enter keeps the line the cursor is on. Whether it was asked with the
    cursor on `volee proposes`: Enter alone never gives `volee looks after it`."""
    asked = ui.sees("good practice · asked once", "▸ volee proposes")
    ui.keys("Enter")
    return asked


def quits(ui):
    """Leaves volee with q, once nothing is over the tree or the list. Whether it ended well."""
    for _ in range(4):
        if shape(ui):
            break
        if told(ui):  # Said in the output, as every report a helper closes.
            _held(ui, lambda: False, 5)
        else:
            ui.keys("Escape", pause=0.6)
    time.sleep(1)  # The q that closed a window, pressed twice, leaves nothing.
    ui.keys("q")
    return ui.sees("volee-ended 0")


def waiting(ui):
    """How many the top line says wait for the person."""
    found = re.search(r"◉ (\d+) waits? for you", ui.screen())
    return int(found.group(1)) if found else 0


def request(ui, *needles, timeout=90):
    """Waits until somebody waits for the person, then opens Messages on what they ask. Whether
    every needle is there: it was, then, for the time a person takes to read. An answer just
    given stays on the screen until Enter goes on, and a line to read until `n` does."""
    if not ui.journey.wait(lambda: waiting(ui), timeout):
        return False
    show(ui, "Messages")
    until = time.monotonic() + 15
    while time.monotonic() < until:
        if ui.sees(*needles, timeout=2):
            time.sleep(1.0)
            return True
        ui.keys("Enter" if " ↵ Next " in ui.screen() else "n")
    return False


def nobody_waits(ui, timeout=15):
    """Whether the top line is there and says that nobody waits for the person: what is left to
    read is said in its place. An answer that waits to leave counts as given."""
    return bool(ui.journey.wait(
        lambda: re.search(r"^ VOLEE +✓ ", ui.screen(), re.M), timeout))


def pick(ui, *digits):
    """Chooses in the request on the screen, once it was there long enough and was read to its
    end, as volee asks. Nothing leaves: whether a choice waits for its Enter."""
    ui.lacks("This just came", timeout=10)
    ui.keys(*digits)
    for _ in range(20):
        if "Read it to its end" not in ui.screen():
            break
        ui.keys("ctrl+d")
    return bool(ui.journey.wait(
        lambda: any(" ↵ " + words in ui.screen() for words in ("Send", "Keep, and go on")), 5))


def answer(ui, *digits, timeout=15):
    """Answers the request on the screen, in Messages or over a conversation: the digits
    choose, Enter sends, and the answer leaves 5 s later. Returns whether it left; what it did
    is for the journey to prove, never a word of the screen."""
    if not pick(ui, *digits):
        return False
    ui.keys("Enter")
    return left(ui, timeout)


def left(ui, timeout=15):
    """Whether the answer Enter just sent is on the screen, then has left: 5 s later."""
    return ui.sees("Your answer:", timeout=5) and ui.lacks("leaves in", timeout=timeout)


def in_words(ui, text, timeout=15):
    """Answers the request on the screen in the person's own words, beside what is ticked. On a
    permission they deny it, and are the reason."""
    ui.lacks("This just came", timeout=10)
    ui.keys("i")
    ui.type(text)
    ui.keys("Enter")
    return left(ui, timeout)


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
    find(ui, name)
    j.require("p is offered for " + name, ui.sees("p view in tmux", timeout=40))
    ui.keys("p")
    pane = j.wait(lambda: next((p for _, p in j.windows() if p.window not in before), None), 20)
    j.require("p opens a tab on " + name, pane, [n for n, _ in j.windows()])
    j.require("which shows it", pane.sees("❯", timeout=30), pane.screen()[-300:])
    # Its word comes once the tab holds: an esc pressed before it would close nothing.
    j.require("volee says where that tab is", ui.sees(name + " is in a new tmux tab", timeout=30),
              ui.screen())
    ui.keys("Escape")
    j.require("esc closes that word", up(ui), ui.screen())
    return pane


def closes(agent):
    """The Bash calls of an agent that run `volee mission close`, with what came back."""
    return [c for c in agent.tool_calls("Bash")
            if "mission close" in c["input"].get("command", "")]


def unfold(ui):
    """Unfolds every folded group of the Worktrees window on the screen."""
    def folded():
        return any("▹" in line for line in inside(ui))
    if not folded():
        return
    ui.keys("g")
    for _ in range(40):
        if "↵ unfold" in ui.screen():
            ui.keys("Enter")
        elif not folded():
            return
        else:
            ui.keys("j")
