"""Is this volee heavier than the one before? Two binaries under the same load, in turns.

    python3 journeys/perf.py --before path/to/volee                  # against a build of this checkout
    python3 journeys/perf.py --before old --volee new --save 1.2.3   # and keep what was measured
    python3 journeys/perf.py --volee path --spread                   # one binary against itself
    python3 journeys/perf.py --volee path --hours 0.5                # a week of work in half an hour
    python3 journeys/perf.py --before old --volee new --count        # which programs each daemon starts

It calls no model and needs no account: the agents do not exist (see `fakeclaude.py`). Before each
version (RELEASING.md), never in CI.

Each binary gets 4, 16 then 40 agents, at rest then at work, with the interface open on the tree,
and the whole is done twice: before, this one, before, this one. Only the difference decides. This
one is worse on a measure when all of its turns are above all those of the other, by more than
the threshold of that measure (`MEASURES`). `--spread` says what a threshold must be above: how far
two runs of the same binary are from each other. Those here come from two or three loads of each
size: provisional. What looks worse is measured once more before it is said.

Then it says how late a state is shown (`--late`: only that). This one alone is judged there, on
time: each change of a few agents among 12, then 40, reaches the interface within `LATE` seconds,
while their commits make volee read git.

`--count` judges nothing and needs no quiet machine: under the same load, it says how many times a
second each daemon starts each kind of program (`git`, `ps`, `claude`), by its arguments. When the
programs the daemon runs cost more, it says which call was added. `--rest N` makes it count N
seconds of rest, not eight: what a daemon starts as its agents come to rest falls in the first
seconds, and a short window says little of a rate.

`--hours` judges the memory of the daemon only: over the second half of its samples, the line of
least squares rises by `MEMORY_RISE_MOST` MB for a thousand events at most (`rises`). A memory that
grows does not depend on how busy the machine is, as a processor time does.

When others used too much of the machine while a window was measured, it says who: the ten
heaviest programs as that window began and as it ended, as the system names them. Those lines name
programs of the machine that ran it: they stay in the output and go to no file that git keeps.

Exit status: 0 not worse, 1 worse (with `--hours`: the memory rose by more than allowed), 2 the
machine was too busy to conclude, 3 it did not run to its end.
"""
import argparse
import collections
import json
import os
import random
import re
import statistics
import subprocess
import sys
import threading
import time
import traceback

import journey as J
import perfkit

SIZES = (4, 16, 40)
REST, WORK = 8, 16
# How long the time from a hook to the screen is taken, once the rest is measured.
PROBED = 6
# In all, building left out: nothing is measured again past it.
BUDGET = 10 * 60
# The part of the machine others may use while a window is measured.
OTHERS = 0.35
# How late a state may be shown, in seconds, with that many agents and over that many changes.
# One second is what is wanted: past the bound, something waits that should not. Provisional.
LATE, LATE_SIZES, CHANGES = 1.5, (12, 40), 30
RESULTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "perf-results")

Measure = collections.namedtuple("Measure", "what unit more least")
# How much worse is worse: `more` is a part of the value before, and `least` a difference below
# which nobody would notice, in the unit of the measure. Both must be passed.
MEASURES = {
    "rest daemon cpu": Measure("daemon at rest, processor", "ms/s", 0.30, 8.0),
    "rest interface cpu": Measure("interface at rest, processor", "ms/s", 0.30, 8.0),
    "rest written": Measure("interface at rest, written", "B/s", 0.30, 500),
    "work daemon cpu": Measure("daemon at work, processor", "ms/s", 0.25, 5.0),
    "work daemon instructions": Measure("daemon at work, instructions", "M/s", 0.10, 10),
    "work children cpu": Measure("programs the daemon runs, processor", "ms/s", 0.25, 20.0),
    # The two lines above, added: judged by `judge` on its own rule, under the one before.
    "work together cpu": Measure("the daemon and its programs, processor", "ms/s", 0.0, 0.0),
    "work interface cpu": Measure("interface at work, processor", "ms/s", 0.25, 5.0),
    "work interface instructions": Measure("interface at work, instructions", "M/s", 0.10, 10),
    "work written": Measure("interface at work, written", "B/s", 0.10, 500),
    # How often it draws: with the two lines above, whether it draws more often or more each time.
    "work drawings": Measure("interface at work, drawings", "/s", None, None),
    "daemon memory peak": Measure("daemon, the most memory it took", "MB", 0.20, 3.0),
    "daemon memory start": Measure("daemon, memory before the work", "MB", 0.20, 3.0),
    "daemon memory end": Measure("daemon, memory after the work", "MB", 0.20, 3.0),
    "daemon memory slope": Measure("daemon, memory while it works", "MB/min", None, None),
    "interface memory peak": Measure("interface, the most memory it took", "MB", 0.30, 6.0),
    "interface memory start": Measure("interface, memory before the work", "MB", 0.30, 6.0),
    "interface memory end": Measure("interface, memory after the work", "MB", 0.30, 6.0),
    "interface memory slope": Measure("interface, memory while it works", "MB/min", None, None),
    "hook median": Measure("a hook waits, median", "ms", 0.30, 0.5),
    "hook slowest": Measure("a hook waits, slowest of a hundred", "ms", 0.60, 8.0),
    "to screen": Measure("from a hook to the screen, median", "ms", 0.25, 40),
    "ls": Measure("volee ls --json, median", "ms", 0.30, 5.0),
    "stored": Measure("database, per event", "B", 0.05, 100),
    # What both were given, which must be the same: no bound, `same_load` says when it is not.
    "load hooks": Measure("the work given, hooks", "", None, None),
    "load pictures": Measure("the work given, pictures read", "", None, None),
    "load bytes": Measure("the work given, per hook", "B", None, None),
    "stored events": Measure("database, events kept", "", None, None),
    # The real `claude` uses more of the processor each time than the one of the run does.
    "rest listings": Measure("claude agents, asked at rest", "/min", 0.30, 6.0),
    "work listings": Measure("claude agents, asked at work", "/min", 0.30, 15.0),
}


# The condition of a release, made precise on 2026-12-31 for the final run of 0.33.0 and judged
# here so that nobody reads it after the fact:
# 1. the daemon and its programs together, processor time at work: under the version before, at
#    every size, with no margin (`TOGETHER`);
# 2. the daemon alone and the interface alone, processor time at work (`ALONE`): at most
#    `ALONE_MORE` over the version before, or, when over, at most `alone_least` more;
# 3. the instructions, and how often `claude agents` is asked in the eight seconds of the rest, are
#    signals (`SIGNALS`): one that is worse is printed with its figure and fails nothing. The
#    listings at rest are counted over a minute by `--count --rest 60`;
# 4. everything else, the delays on the screen first, as it was judged before.
TOGETHER = "work together cpu"
ALONE = ("work daemon cpu", "work interface cpu")
ALONE_MORE = 0.10
SIGNALS = ("work daemon instructions", "work interface instructions", "rest listings")


def alone_least(size):
    """How much more of the processor, in ms/s, the daemon alone or the interface alone may use
    at work with `size` agents when it is more than `ALONE_MORE` over: 1 % of one core with 4
    agents, 3 % with 40, a straight line between the two and no more beyond them."""
    return 10.0 + 20.0 * (min(max(size, 4), 40) - 4) / 36


# ---- what is on screen while it is measured -----------------------------------------------------

Scene = collections.namedtuple("Scene", "about opens")


def _tree(_bench):
    """volee opens on it."""


# A scene opens what is to be measured, once, on an interface that is ready: it may send keys with
# `bench.tmux("send-keys", "-t", "perf", ...)`, start programs or put agents in another state.
# What it shows must be in both binaries.
SCENES = {"tree": Scene("the tree, as volee opens", _tree)}


# ---- one load -----------------------------------------------------------------------------------

def slope(points):
    """How much `[(second, value), ...]` rises in a minute: the line of least squares."""
    middle = statistics.fmean(at for at, _ in points)
    level = statistics.fmean(value for _, value in points)
    spread = sum((at - middle) ** 2 for at, _ in points)
    return 60 * sum((at - middle) * (value - level) for at, value in points) / spread


class Window:
    """What the daemon, the interface and the rest of the machine used between two moments."""

    def __init__(self, bench):
        self.bench, self.pids = bench, (bench.daemon.pid, bench.interface)
        self.memory = ([], [])
        # Who uses the machine as the window begins and as it ends: asked outside of it.
        self.heaviest = [perfkit.heaviest()]
        self.first = self._look()

    def _look(self):
        mine = os.times()
        return (time.time(), [perfkit.usage(pid) for pid in self.pids], self.bench.written(),
                perfkit.machine_seconds(), sum(mine[:4]), self.bench.claude.asked())

    def sample(self):
        for kept, pid in zip(self.memory, self.pids):
            kept.append((time.time() - self.first[0], perfkit.usage(pid)["memory"]))

    def end(self):
        now, uses, written, machine, mine, asked = self._look()
        self.heaviest.append(perfkit.heaviest())
        clock, before, was_written, was_machine, was_mine, was_asked = self.first
        seconds = now - clock
        rate = [{key: None if use[key] is None else (use[key] - was[key]) / seconds
                 for key in ("cpu", "children", "instructions")} for use, was in zip(uses, before)]
        known = sum(one["cpu"] + one["children"] for one in rate) + (mine - was_mine) / seconds
        others = ((machine - was_machine) / seconds - known) / os.cpu_count()
        return {"daemon": rate[0], "interface": rate[1], "memory": [use["memory"] for use in uses],
                "peak": [use["peak"] for use in uses],
                "listings": 60 * (asked - was_asked) / seconds,
                "written": (written - was_written) / seconds, "others": max(0.0, others),
                "heaviest": tuple(self.heaviest)}


class Drawings(threading.Thread):
    """Counts how often the interface writes to its terminal: what it writes after it wrote nothing
    for four milliseconds is another drawing. Two that are closer count for one."""

    def __init__(self, bench):
        super().__init__(daemon=True)
        self.bench, self.count, self.over = bench, 0, threading.Event()

    def run(self):
        size, last = self.bench.written(), 0.0
        while not self.over.is_set():
            now, at = self.bench.written(), time.perf_counter()
            if now != size:
                if at - last > 0.004:
                    self.count += 1
                size, last = now, at
            time.sleep(0.001)

    def end(self):
        self.over.set()
        self.join()
        return self.count


def work_plan(bench, agents, seconds, rng):
    """What `agents` send in a window: a call every two or three seconds each, its result a
    moment later. Made before the window, so that making it is not measured."""
    planned = []
    for agent in agents:
        at = rng.uniform(0, 2.5)
        while at < seconds:
            for place, (event, body) in enumerate(agent.next()):
                planned.append((at + 0.5 * place, agent, event, body))
            at += rng.uniform(1.5, 3.5)
    return sorted(planned, key=lambda one: one[0])


# What a window volee opens by itself says of the key that sets it aside: the question it asks
# once of what it does by itself, since 0.32.0. A person answers it once; left open, it is drawn
# over the tree at each frame of the measure, and only in the version that asks it.
ASIDE = "esc not now"


def ready(bench):
    """Waits until the interface shows agents and nothing moved for longer than the daemon takes
    to ask again who is there: what git says of the last folders comes with a later answer, and
    would be drawn in the window that measures the rest. A window volee opened by itself over
    the tree (`ASIDE`) is set aside first, as a person does once."""
    until, last, still = time.time() + 60, None, 0
    while time.time() < until:
        screen = re.sub(r"\d+", "", bench.screen())
        still = still + 1 if screen == last else 0
        if ASIDE in screen:
            bench.tmux("send-keys", "-t", "perf", "Escape")
            still = 0
        elif "agent-" in screen and still >= 7:
            return
        last = screen
        time.sleep(1)
    if last is None or "agent-" not in last or ASIDE in last:
        raise RuntimeError("the interface shows no agent, or a window stays over them:\n"
                           + bench.screen())


def working(bench, agents):
    """Claude Code says that `agents` work and the others rest, and volee had the time to read it:
    it asks every five seconds, and shows what an agent does only while it works."""
    for agent in bench.agents:
        agent.busy = agent in agents
    bench.claude.list()
    time.sleep(6)


def shown(bench, wanted=2):
    """The agents whose last command can be read on screen: on them, a hook is timed up to it.
    What volee knows of the selected one is opened first, in any version: a tree that shows the
    commands by itself would else be measured against one that does not, behind what is open."""
    bench.tmux("send-keys", "-t", "perf", "o")
    for _ in range(2):
        time.sleep(1)
        seen, asked = bench.written(), {}
        for agent in bench.agents:
            mark, said = agent.ask_shown()
            asked[mark] = agent
            bench.post(*said)
        found = [asked[mark] for mark in bench.appears(list(asked), seen, 1.5)]
        if found:
            return found[:wanted]
    raise RuntimeError("no agent shows what it does:\n" + bench.screen())


def load(binary, count, scene, work, calls=None, rest_for=REST, had_it=None, sampled=None):
    """Everything measured on `binary` with `count` agents, by the names of `MEASURES`. With
    `calls`, a dictionary, the programs its daemon started are counted too and left there:
    `{"rest": {kind: times a second}, "work": ...}`. With `had_it`, a list, who had the machine in
    each window is left there, for `who_had_it`. With `sampled`, the start of a path, the system
    samples the daemon and the interface while they work (`sampling`): such a load judges nothing.

    The work is the same for any binary: every agent does it, on the scene as it was opened, and
    nothing in it depends on what a binary shows. The time from a hook to the screen is taken
    after, with what volee knows of an agent open, which shows its last command in any version:
    what that sends and opens is in no other measure."""
    rng, found = random.Random(count), {}
    with perfkit.Bench(binary, work, counted=calls is not None) as bench:
        bench.start_daemon()
        bench.people(count)
        bench.start_interface()
        ready(bench)
        scene.opens(bench)
        time.sleep(1)
        window, began = Window(bench), time.time()
        time.sleep(rest_for)
        rest = window.end()
        if calls is not None:
            calls["rest"] = by_second(bench, began)

        working(bench, bench.agents)
        planned = work_plan(bench, bench.agents, WORK, rng)
        waits = []
        window, drawings, began = Window(bench), Drawings(bench), time.time()
        drawings.start()
        samples = sampling(bench, sampled) if sampled else []
        playing = threading.Thread(target=lambda: waits.extend(bench.play(planned)))
        playing.start()
        while playing.is_alive():
            window.sample()
            time.sleep(rng.uniform(0.5, 0.9))
        playing.join()
        for sample in samples:
            sample.wait(timeout=120)
        drawn = drawings.end() / (time.time() - began)
        worked = window.end()
        if calls is not None:
            calls["work"] = by_second(bench, began)
        if len(waits) != len(planned):
            raise RuntimeError("{} hooks of {} were answered".format(len(waits), len(planned)))

        listed = []
        for _ in range(15):
            began = time.perf_counter()
            bench.run(bench.binary, "ls", "--json")
            listed.append((time.perf_counter() - began) * 1000)
        events, stored = bench.stored()

        probes = shown(bench)
        others = [agent for agent in bench.agents if agent not in probes]
        playing = threading.Thread(target=bench.play, args=(work_plan(bench, others, PROBED, rng),))
        playing.start()
        times, turn = [], 0
        while playing.is_alive():
            times.append(bench.time_to_screen(probes[turn % len(probes)]))
            turn += 1
            time.sleep(rng.uniform(0.2, 0.4))
        playing.join()

    seen = [one for one in times if one is not None]
    if len(seen) < len(times) * 0.8:
        raise RuntimeError("{} hooks of {} reached the screen".format(len(seen), len(times)))
    waits.sort()
    found.update({
        "rest daemon cpu": rest["daemon"]["cpu"] * 1000,
        "rest interface cpu": rest["interface"]["cpu"] * 1000,
        "rest written": rest["written"],
        "rest listings": rest["listings"],
        "work listings": worked["listings"],
        "work daemon cpu": worked["daemon"]["cpu"] * 1000,
        "work daemon instructions": worked["daemon"]["instructions"],
        "work children cpu": worked["daemon"]["children"] * 1000,
        "work interface cpu": worked["interface"]["cpu"] * 1000,
        "work interface instructions": worked["interface"]["instructions"],
        "work written": worked["written"],
        "work drawings": drawn,
        "hook median": statistics.median(waits),
        "hook slowest": waits[min(len(waits) - 1, int(len(waits) * 0.99))],
        "to screen": statistics.median(seen),
        "ls": statistics.median(listed),
        "stored": stored / events,
        "load hooks": len(planned),
        "load pictures": sum(b'"image/png"' in body for _, _, _, body in planned),
        "load bytes": sum(len(body) for _, _, _, body in planned) / len(planned),
        "stored events": events,
    })
    for place, who in enumerate(("daemon", "interface")):
        found[who + " memory peak"] = worked["peak"][place]
        found[who + " memory start"] = rest["memory"][place]
        # What a program took to start is given back little by little: one look would fall anywhere.
        looks = [value for _, value in window.memory[place]]
        found[who + " memory end"] = statistics.median(looks[len(looks) // 2:])
        found[who + " memory slope"] = slope(window.memory[place])
    if had_it is not None:
        had_it.extend((name, one["others"]) + one["heaviest"]
                   for name, one in (("at rest", rest), ("at work", worked)))
    return found, max(rest["others"], worked["others"])


# ---- which programs the daemon starts -----------------------------------------------------------

def by_second(bench, began):
    """`{kind: times a second}` of the programs the daemon started since `began`."""
    now = time.time()
    return {kind: times / (now - began) for kind, times in bench.called(began, now).items()}


def count(binaries, sizes, scene, work, say=print, rest=REST):
    """`{size: (calls before, calls of this one)}`: one load of each, which judges nothing. `rest`
    is how many seconds of rest are counted."""
    counted = {}
    for size in sizes:
        counted[size] = ({}, {})
        for side, binary in enumerate(binaries):
            load(binary, size, scene, work, counted[size][side], rest)
            say("  {:>3} agents, {}: counted".format(size, ("before", "this one")[side]))
    return counted


def program(kind):
    return os.path.basename(kind.split(" ", 1)[0])


def count_table(counted, wide=96):
    """The calls of each size, at work then at rest: each kind and each program, a second, the
    kinds that this one starts the most more than before first."""
    lines = []
    for size, sides in counted.items():
        for when in ("work", "rest"):
            before, after = (side.get(when, {}) for side in sides)
            lines += ["", "{} agents, at {}: programs the daemon starts, a second".format(
                size, when), "{:<{}}{:>9}{:>9}{:>9}".format("", wide, "before", "this one",
                                                            "more")]
            kinds = sorted(set(before) | set(after),
                           key=lambda kind: (before.get(kind, 0) - after.get(kind, 0), kind))
            totals = collections.defaultdict(lambda: [0.0, 0.0])
            for kind in kinds:
                was, now = before.get(kind, 0.0), after.get(kind, 0.0)
                totals[program(kind)][0] += was
                totals[program(kind)][1] += now
                lines.append("{:<{}}{:>9.2f}{:>9.2f}{:>+9.2f}".format(
                    kind if len(kind) <= wide else kind[:wide - 3] + "...", wide, was, now,
                    now - was))
            totals["every program"] = [sum(before.values()), sum(after.values())]
            for name, (was, now) in totals.items():
                lines.append("{:<{}}{:>9.2f}{:>9.2f}{:>+9.2f}".format(
                    "all of " + name if name != "every program" else name, wide, was, now,
                    now - was))
    return lines


# ---- where the time goes ------------------------------------------------------------------------

# How long the system samples a program at work, in seconds: within the work, which lasts `WORK`.
SAMPLED = WORK - 4
# Where a thread waits and does nothing: what ends there is left out. A `read` too, which waits
# for a program the daemon started: the time to read a file is not in the table.
WAITS = ("__psynch_cvwait", "__psynch_mutexwait", "kevent", "kevent64", "mach_msg",
         "mach_msg2_trap", "__ulock_wait", "__semwait_signal", "semaphore_wait_trap",
         "semaphore_timedwait_trap", "__workq_kernreturn", "__select", "poll", "__wait4",
         "waitpid", "read", "__read_nocancel", "__accept", "__recvfrom", "nanosleep")
PROGRAMS = ("daemon", "interface")
_NODE = re.compile(r"^(\s+[+!:| ]*?)(\d+) (.+?)  \(in ([^)]+)\)")
_THREAD = re.compile(r"^\s+(\d+) Thread_")
_HASH = re.compile(r"::h[0-9a-f]{16}$")


def sampling(bench, path):
    """Has the system sample the daemon and the interface for `SAMPLED` seconds, a thousand times
    a second, into `<path>-daemon.txt` and `<path>-interface.txt` (macOS only). Returns the two
    programs that do it."""
    if not os.path.exists("/usr/bin/sample"):
        raise RuntimeError("--sample needs /usr/bin/sample, which only macOS has")
    return [subprocess.Popen(["/usr/bin/sample", str(pid), str(SAMPLED), "-file",
                              "{}-{}.txt".format(path, who)],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            for who, pid in zip(PROGRAMS, (bench.daemon.pid, bench.interface))]


def on_processor(text):
    """`(ms a second, {(function, library): ms a second})` of what `sample` wrote: for each
    function, how long it, or something it called, was doing something. A sample that ends where
    a thread waits (`WAITS`) is left out, and a function that calls itself is counted once. A
    busy system takes fewer samples than it was asked: a second is as many samples as the thread
    that lived the whole time has, over `SAMPLED`."""
    total, within, stack, most = 0, collections.Counter(), [], 0

    def leave():
        nonlocal total
        _, name, samples, below = stack.pop()
        own = samples - below
        if own > 0 and name[0] not in WAITS:
            total += own
            for one in {name} | {above[1] for above in stack}:
                within[one] += own

    graph = False
    for line in text.splitlines():
        if line.startswith("Call graph:"):
            graph = True
        elif graph and (line.startswith("Total number in stack") or not line.strip()):
            break
        elif graph and (thread := _THREAD.match(line)):
            most = max(most, int(thread[1]))
            while stack:
                leave()
        elif graph and (node := _NODE.match(line)):
            depth, samples = len(node[1]), int(node[2])
            while stack and stack[-1][0] >= depth:
                leave()
            if stack:
                stack[-1][3] += samples
            stack.append([depth, (_HASH.sub("", node[3]), node[4]), samples, 0])
    while stack:
        leave()
    second = (most / SAMPLED) or 1.0
    return total * 1000 / second / SAMPLED, {
        name: samples * 1000 / second / SAMPLED for name, samples in within.items()}


# In a name as Rust writes it in a binary (`_R...`): a reference to an earlier part of the
# name, the hash of a crate, or a word with its length before it.
_PART = re.compile(r"B[0-9a-zA-Z]*_|s[0-9a-zA-Z]{0,13}_|(\d+)")


def plain(name):
    """The path of a function of Rust, read from its name in a binary:
    `volee_daemon::digest::Digests::advance`. That name holds the hash of each crate, which
    changes with every build: two versions never give the same one to the same function. Any
    other name is given back as it is."""
    if not name.startswith("_R"):
        return name
    words, at = [], 2
    while at < len(name):
        part = _PART.match(name, at)
        if not part:
            at += 1
        elif part[1] is None:
            at = part.end()
        else:
            start = part.end() + (name[part.end():part.end() + 1] == "_")
            if int(part[1]):
                words.append(name[start:start + int(part[1])])
            at = start + int(part[1])
    return "::".join(words) or name


def sample_table(path, most=40, wide=96):
    """For the daemon then the interface, the functions of volee in which this one spends the
    most more than the one before, in ms a second, from the files `sampling` wrote under
    `path`. Functions are compared by their path (`plain`): the closures and the copies of one
    function share it, and the longest of them is kept, since each already counts what it
    calls."""
    lines = []
    for who in PROGRAMS:
        sides = []
        for side in ("before", "this-one"):
            with open("{}-{}-{}.txt".format(path, side, who), errors="replace") as file:
                sides.append(on_processor(file.read()))
        (was_all, was), (now_all, now) = sides
        lines += ["", "{}, 40 agents at work: where it is on the processor, ms a second".format(
            who), "{:<{}}{:>9}{:>9}{:>9}".format("", wide, "before", "this one", "more")]
        # Each binary has its own name: a function of volee is in the library named as it.
        ours = {plain(name) for name, library in set(was) | set(now)
                if library.startswith("volee")}
        both = {name: tuple(max((v for (n, library), v in side.items()
                                 if library.startswith("volee") and plain(n) == name),
                                default=0.0) for side in (was, now))
                for name in ours}
        rows = sorted(both.items(), key=lambda row: (row[1][0] - row[1][1], row[0]))
        for name, (before, after) in rows[:most]:
            lines.append("{:<{}}{:>9.1f}{:>9.1f}{:>+9.1f}".format(
                name if len(name) <= wide else name[:wide - 3] + "...", wide, before, after,
                after - before))
        lines.append("{:<{}}{:>9.1f}{:>9.1f}{:>+9.1f}".format(
            "all of it", wide, was_all, now_all, now_all - was_all))
        if not any(name != "???" for name in ours):
            lines.append("no function of volee has a name: these binaries were built stripped "
                         "(build them with CARGO_PROFILE_RELEASE_STRIP=false)")
    return lines


def sample(binaries, size, scene, work, path, say=print):
    """One load of each binary with `size` agents, sampled while it works. Judges nothing: a
    program that is sampled is slower."""
    for side, binary in zip(("before", "this-one"), binaries):
        load(binary, size, scene, work, sampled="{}-{}".format(path, side))
        say("  {:>3} agents, {}: sampled".format(size, side.replace("-", " ")))
    return sample_table(path)


# ---- how late a state is shown ------------------------------------------------------------------

def one_change(bench, agent, number):
    """`agent` goes to work, or rests after it changed a file, committed one time in two. Returns
    `(when, session, state)`."""
    agent.busy = not agent.busy
    if agent.busy:
        said = agent.body("UserPromptSubmit", prompt="Go on")
    else:
        with open(os.path.join(agent.cwd, "part{}.txt".format(number % 20)), "a") as file:
            file.write("change {}\n".format(number))
        if number % 2:
            bench.work.git(agent.cwd, "commit", "-q", "-am", "change {}".format(number))
        said = agent.body("Stop", last_assistant_message="It is written.", background_tasks=[])
    bench.claude.list()
    at = time.time()
    bench.post(*said)
    return at, agent.session, "working" if agent.busy else "idle"


def lateness(binary, count, who=None):
    """The seconds from each change of a state to the snapshot that says it to an interface, and
    what others used of the machine. Drawing it takes a few hundredths of a second more. `who`, a
    list, is given who used the machine, as `load` gives it."""
    # Repositories of its own: the changes stay in them.
    with perfkit.Work() as work, perfkit.Bench(binary, work) as bench:
        bench.start_daemon()
        bench.people(count)
        bench.start_interface()
        ready(bench)
        seen, changes = [], []
        threading.Thread(target=bench.follow, args=(seen,), daemon=True).start()
        time.sleep(4)
        window, first = Window(bench), time.time()
        for number in range(CHANGES):
            time.sleep(max(0.0, first + 1.5 * number - time.time()))
            # Five of them: each is left alone long enough for its change to be seen.
            changes.append(one_change(bench, bench.agents[1 + number % 5], number))
        time.sleep(5)
        ended = window.end()
        others = ended["others"]
        if who is not None:
            who.append(("as states change", others) + ended["heaviest"])
    waited = []
    for at, session, state in changes:
        shown = (when - at for when, states in seen if when > at and states.get(session) == state)
        waited.append(next(shown, float("inf")))
    return waited, others


def is_late(binary, say):
    """Whether a state is shown later than `LATE`; says what was seen."""
    late = False
    for count in LATE_SIZES:
        for again in (False, True):
            who = []
            waited, others = lateness(binary, count, who)
            if max(waited) <= LATE or others <= OTHERS:
                break
            for line in who_had_it(who):
                say(line)
            if again:
                raise TooBusy
        say("a state is shown, {} agents: median {:.2f} s, slowest {:.2f} s of {} ({} over 1 s){}"
            .format(count, statistics.median(waited), max(waited), len(waited),
                    sum(one > 1 for one in waited), "  LATE" if max(waited) > LATE else ""))
        late |= max(waited) > LATE
    return late


# ---- the comparison -----------------------------------------------------------------------------

class TooBusy(Exception):
    """Something else uses the machine: nothing can be said."""


def who_had_it(who):
    """The lines that name who had the machine in each window others used too much of: the
    heaviest programs as it began and as it ended, as the system says them. `who` is what `load`
    leaves: `(window, part others used, programs at the start, programs at the end)`."""
    lines = []
    for window, others, began, ended in who:
        if others <= OTHERS:
            continue
        lines.append("    {}, others used {:.0%}. The heaviest programs as it began (percent of "
                     "one core, pid, command):".format(window, others))
        lines.extend("      " + one for one in began)
        lines.append("    and as it ended:")
        lines.extend("      " + one for one in ended)
    return lines


def quiet_load(binary, count, scene, work, say):
    """`load`, done again once when something else used the machine meanwhile. Each time, it says
    who had the machine."""
    for again in (False, True):
        who = []
        found, others = load(binary, count, scene, work, had_it=who)
        if others <= OTHERS:
            return found
        say("  others used {:.0%} of the machine: {}".format(
            others, "measured again" if not again else "too much to conclude"))
        for line in who_had_it(who):
            say(line)
    raise TooBusy


class NotTheSameLoad(Exception):
    """The two binaries were not given the same work: no measure of one says anything of the other."""


def same_load(runs):
    """Raises when a turn was given another work than the others with as many agents."""
    for size, measures in runs.items():
        for name in ("load hooks", "load pictures", "load bytes", "stored events"):
            before, after = measures[name]
            if len(set(before + after)) != 1:
                raise NotTheSameLoad("{} agents, {}: {} before, {} for this one".format(
                    size, MEASURES[name].what, before, after))


def judge(name, before, after, size=None):
    """`(change, worse)` of one measure with `size` agents, from the turns of each binary. The
    lines of the condition of a release (`TOGETHER`, `ALONE`) are judged on their means alone: a
    turn that happens to be better excuses nothing."""
    was, now = statistics.fmean(before), statistics.fmean(after)
    change = (now - was) / was if was else (0.0 if now == was else float("inf"))
    if name == TOGETHER:
        return change, now >= was
    if name in ALONE and size is not None:
        return change, change > ALONE_MORE and now - was > alone_least(size)
    more, least = MEASURES[name].more, MEASURES[name].least
    worse = (more is not None and change > more and now - was > least
             and min(after) > max(before))
    return change, worse


def together(measures):
    """Adds to the `measures` of one size the daemon and its programs together, turn by turn."""
    parts = [measures.get(name) for name in ("work daemon cpu", "work children cpu")]
    if all(parts):
        measures[TOGETHER] = tuple([own + programs for own, programs in zip(*sides)]
                                   for sides in zip(*parts))


def compare(binaries, sizes, scene, work, say=print, budget=BUDGET):
    """`{size: {measure: (turns before, turns after)}}` and the measures that are worse."""
    began, longest = time.time(), 0
    runs = {size: collections.defaultdict(lambda: ([], [])) for size in sizes}

    def turn(size):
        nonlocal longest
        for side, binary in enumerate(binaries):
            clock = time.time()
            for name, value in quiet_load(binary, size, scene, work, say).items():
                if value is not None:
                    runs[size][name][side].append(value)
            longest = max(longest, time.time() - clock)
            say("  {:>3} agents, {}: {:.0f} s".format(size, ("before", "this one")[side],
                                                      time.time() - clock))

    def worse(size):
        together(runs[size])
        return [name for name, sides in runs[size].items()
                if name not in SIGNALS and judge(name, *sides, size)[1]]

    for _ in range(2):
        for size in sizes:
            turn(size)
    for size in sizes:
        if worse(size) and time.time() - began + 2 * longest < budget:
            say("  worse with {} agents ({}): once more".format(size, ", ".join(worse(size))))
            turn(size)
    same_load(runs)
    return runs, {size: worse(size) for size in sizes}


def table(runs, worse):
    lines = []
    for size, measures in runs.items():
        lines += ["", "{} agents{}{:>12}{:>12}{:>9}{:>9}".format(
            size, " " * (43 - len(str(size))), "before", "this one", "change", "spread")]
        for name, (before, after) in measures.items():
            measure = MEASURES[name]
            change, is_worse = judge(name, before, after, size)
            mark = "  WORSE" if name in worse[size] else ""
            if is_worse and name in SIGNALS:
                mark = "  worse, a signal: it fails nothing"
            lines.append("{:<44}{:<7}{:>12.1f}{:>12.1f}{:>+9.0%}{:>9.0%}{}".format(
                measure.what, measure.unit, statistics.fmean(before), statistics.fmean(after),
                change, max(apart(before), apart(after)), mark))
    return lines


def apart(turns):
    """How far the turns of one binary are from each other, as a part of their mean."""
    mean = statistics.fmean(turns)
    return (max(turns) - min(turns)) / abs(mean) if mean else 0.0


def version(binary):
    return subprocess.run([binary, "--version"], capture_output=True, text=True,
                          check=True).stdout.split()[-1]


def save(name, runs, worse, binaries, scene):
    os.makedirs(RESULTS, exist_ok=True)
    path = os.path.join(RESULTS, name + ".json")
    kept = {"before": version(binaries[0]), "version": version(binaries[1]), "scene": scene,
            "agents": {size: {measure: {"unit": MEASURES[measure].unit,
                                        "before": [round(x, 2) for x in sides[0]],
                                        "after": [round(x, 2) for x in sides[1]]}
                              for measure, sides in measures.items()}
                       for size, measures in runs.items()},
            "worse": {size: names for size, names in worse.items() if names}}
    # One measure a line, so that two versions can be compared by eye and by git.
    text = re.sub(r"\[\s+([^\]]*?)\s+\]", lambda m: "[" + " ".join(m[1].split()) + "]",
                  json.dumps(kept, indent=1))
    J.write_text(path, text + "\n")
    return path


# ---- a week of work -----------------------------------------------------------------------------

# The most the memory of the daemon may rise while hooks come, in MB for a thousand events, over the
# second half of a run (`rises`). Fixed before the runs of 0.33.0, for its long steady run of
# 200000 events: a run over it fails, and is said as it is.
MEMORY_RISE_MOST = 0.02


def rises(points):
    """How much `[(events, MB), ...]` rises for a thousand events over its second half: the line of
    least squares through the samples of that half, so that one sample decides nothing."""
    second = points[len(points) // 2:]
    return slope(second) * 1000 / 60


def memory_held(rise, most=MEMORY_RISE_MOST):
    """The line that judges the memory of the daemon, and whether it holds."""
    held = rise <= most
    return held, "memory of the daemon: {:+.4f} MB for a thousand events, {:.2f} at most: {}".format(
        rise, most, "held" if held else "MISSED")


def week(binary, hours, events, count, steady, out, parts=1):
    """As many hooks as a week of work, faster, with what a week does beside them: sessions that
    end and begin, `/clear`, missions opened and closed. `steady` leaves only the hooks: what grows
    then does not come from the number of sessions. One line of `out` for each sample. Between two
    of its `parts` it rests until it is told to go on: the same daemon, so nothing is lost. Says
    whether the memory of the daemon held (`MEMORY_RISE_MOST`)."""
    rng = random.Random(7)
    with perfkit.Work() as work, perfkit.Bench(binary, work) as bench:
        bench.start_daemon()
        bench.people(count)
        bench.start_interface()
        ready(bench)
        time.sleep(5)
        began, posted, sessions, missions, sampled = time.time(), 0, count, 0, 0
        rested = 0
        points = []
        print("events sessions missions daemon_MB interface_MB database_MB", file=out, flush=True)
        while posted < events:
            planned = work_plan(bench, bench.agents[1:], 20, rng)
            bench.claude.list()
            bench.play(planned, on_time=False)
            posted += len(planned)
            if not steady:
                sessions += another_session(bench, rng)
                if posted // 1500 > missions:
                    missions += 1
                    a_mission(bench, missions)
            if posted - sampled >= events / 100 or posted >= events:
                sampled = posted
                time.sleep(1)
                memory = [perfkit.usage(pid)["memory"]
                          for pid in (bench.daemon.pid, bench.interface)]
                points.append((posted, *memory))
                print("{} {} {} {:.1f} {:.1f} {:.1f}".format(
                    posted, sessions, missions, *memory, bench.stored()[1] / 1e6),
                    file=out, flush=True)
            # Not faster than asked: what volee does by the clock must have the time to happen.
            time.sleep(max(0.0, began + hours * 3600 * posted / events - time.time()))
            if posted < events and posted * parts // events > rested:
                rested = posted * parts // events
                began += rest(bench, out)
        for place, who in ((1, "daemon"), (2, "interface")):
            print("{}: {:+.4f} MB for a thousand events over the second half ({} samples)".format(
                who, rises([(p[0], p[place]) for p in points]), len(points) - len(points) // 2),
                file=out)
        held, said = memory_held(rises([(p[0], p[1]) for p in points]))
        print(said, file=out, flush=True)
        for who, pid in (("daemon", bench.daemon.pid), ("interface", bench.interface)):
            print("\n{}, by the system:\n{}".format(who, regions(pid)), file=out, flush=True)
        return held


def rest(bench, out):
    """Waits, with every agent at rest, until the file it names is there. Returns the seconds."""
    paused, go = time.time(), bench.root + ".go"
    for agent in bench.agents:
        agent.busy = False
        bench.post(*agent.body("Stop", last_assistant_message="Done.", background_tasks=[]))
    bench.claude.list()
    print("# at rest, the machine is free: `touch {}` to go on".format(go), file=out, flush=True)
    while not os.path.exists(go):
        time.sleep(1)
    os.remove(go)
    print("# on again after {:.0f} s: daemon {:.1f} MB, interface {:.1f} MB".format(
        time.time() - paused, *(perfkit.usage(pid)["memory"]
                                for pid in (bench.daemon.pid, bench.interface))),
        file=out, flush=True)
    return time.time() - paused


def regions(pid):
    """What macOS says of the memory of a process: how much its allocator gave out, and how much
    it keeps without using it."""
    if sys.platform != "darwin":
        return "(only on macOS)"
    said = subprocess.run(["vmmap", "--summary", str(pid)], capture_output=True, text=True,
                          check=False).stdout
    return "\n".join(line for line in said.splitlines()
                     if re.match(r"Physical footprint|MALLOC|mapped file|TOTAL|\s+VIRTUAL|"
                                 r"MALLOC ZONE|\S*MallocZone|=====", line))


def another_session(bench, rng):
    """One agent goes on in a new session: half the time by `/clear`, else in a new program."""
    agent = rng.choice(bench.agents[1:])
    cleared = rng.random() < 0.5
    bench.post(*agent.body("Stop", last_assistant_message="Done.", background_tasks=[]))
    bench.post(*agent.body("SessionEnd", reason="clear" if cleared else "prompt_input_exit"))
    if cleared:
        agent.clear()
        bench.claude.list()
    else:
        bench.claude.replace(agent)
    bench.post(*agent.start("clear" if cleared else "startup"), pid=agent.process.pid)
    return 1


def a_mission(bench, number):
    """A mission opened with two agents that sleep, then closed once they are gone."""
    name = "week-{}".format(number)
    path, _ = bench.work.repository(name, 0)
    # As `volee launch worker` does: the first one is launched for no mission, and the daemon opens
    # one, named after it, that nobody coordinates. Only the daemon says so of a mission: one that
    # is written from here would wait for its coordinator, and not close.
    workers = [bench.launch(name, path), bench.launch(name + "-1", path, mission=name)]
    bench.play([(0, worker, *said) for _ in range(11) for worker in workers
                for said in worker.next()], on_time=False)
    for worker in workers:
        bench.post(*worker.body("SessionEnd", reason="prompt_input_exit"))
        bench.claude.leave(worker)
    time.sleep(6)  # The daemon reads who is there every five seconds.
    bench.ask("records.close_mission", {"name": name, "summary": "Done.", "leaves": [
        worker.session for worker in workers], "undone": list(range(1, 20))})


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--volee", metavar="PATH", help="this version (default: build it)")
    parser.add_argument("--before", metavar="PATH", help="the version before")
    parser.add_argument("--spread", action="store_true",
                        help="compare --volee with itself: how far two runs are from each other")
    parser.add_argument("--late", action="store_true",
                        help="only how late --volee shows a state")
    parser.add_argument("--count", action="store_true",
                        help="only which programs each daemon starts, by their arguments")
    parser.add_argument("--rest", type=int, default=REST, metavar="SECONDS",
                        help="with --count: count that many seconds of rest (default {})".format(
                            REST))
    parser.add_argument("--sample", metavar="PATH",
                        help="only where each daemon and each interface is on the processor at "
                             "work with 40 agents (macOS): the samples are kept as PATH-*.txt")
    parser.add_argument("--agents", type=int, action="append", metavar="N",
                        help="one size only (repeatable; default 4, 16 and 40)")
    parser.add_argument("--scene", choices=sorted(SCENES), default="tree")
    parser.add_argument("--save", metavar="VERSION", help="keep the measures in perf-results/")
    parser.add_argument("--hours", type=float, help="a week of work in that many hours")
    parser.add_argument("--events", type=int, default=50_000, help="with --hours: hooks in all")
    parser.add_argument("--steady", action="store_true",
                        help="with --hours: hooks only, no session and no mission comes or goes")
    parser.add_argument("--parts", type=int, default=1, metavar="N",
                        help="with --hours: rest N-1 times on the way, until told to go on")
    args = parser.parse_args()
    if not (args.before or args.spread or args.hours or args.late):
        parser.error("--before is needed: only the difference between two versions says something")
    J.as_the_person()
    after = os.path.abspath(args.volee) if args.volee else J.build()
    if args.hours:
        held = week(after, args.hours, args.events, (args.agents or [16])[0], args.steady,
                    sys.stdout, args.parts)
        return 0 if held else 1
    say = lambda line: print(line, flush=True)
    began = time.time()
    try:
        if args.late:
            return 1 if is_late(after, say) else 0
        binaries = (after if args.spread else os.path.abspath(args.before), after)
        print("before: {}, this one: {}".format(*map(version, binaries)), flush=True)
        if args.count:
            with perfkit.Work() as work:
                counted = count(binaries, args.agents or SIZES, SCENES[args.scene], work, say,
                                args.rest)
            print("\n".join(count_table(counted)))
            return 0
        if args.sample:
            with perfkit.Work() as work:
                lines = sample(binaries, (args.agents or [40])[0], SCENES[args.scene], work,
                               os.path.abspath(args.sample), say)
            print("\n".join(lines))
            return 0
        with perfkit.Work() as work:
            runs, worse = compare(binaries, args.agents or SIZES, SCENES[args.scene], work,
                                  say=say)
        late = not args.spread and is_late(after, say)
    except TooBusy:
        print("the machine is too busy: nothing is concluded")
        return 2
    except Exception:  # Not 1, which says that this version is worse.
        traceback.print_exc()
        return 3
    print("\n".join(table(runs, worse)))
    if args.save:
        print("\nkept in " + save(args.save, runs, worse, binaries, args.scene))
    said = [word for word, is_so in (("WORSE", any(worse.values())), ("LATE", late)) if is_so]
    print("\n{} in {:.0f} s".format(" and ".join(said) or "not worse", time.time() - began))
    return 1 if said else 0


if __name__ == "__main__":
    sys.exit(main())
