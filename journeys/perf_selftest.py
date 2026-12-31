"""What `perf.py` concludes from invented measures. Starts nothing: `python3 journeys/perf_selftest.py`."""
import ast
import inspect
import os
import random
import sys
import tempfile
from unittest import mock

import fakeclaude
import perf
import perfkit


# What every load was given: `compare` refuses turns that were not given the same.
GIVEN = {"load hooks": 100, "load pictures": 4, "load bytes": 9000.0, "stored events": 120}


# What `sample` writes, in short: a thread that works (10 in `main` itself, 20 in `snapshot`
# itself, 40 in `sort`, which calls itself, 10 of them in `memmove`) and waits for 30, and a
# thread that only waits.
SAMPLE = """Analysis of sampling volee (pid 1) every 1 millisecond
Call graph:
    100 Thread_1   DispatchQueue_1: com.apple.main-thread  (serial)
    + 100 start  (in dyld) + 6076  [0x1]
    +   100 main::h0123456789abcdef  (in volee-a) + 36  [0x2]
    +     60 snapshot::h0123456789abcdef  (in volee-a) + 8  [0x3]
    +     ! 40 sort::hfedcba9876543210  (in volee-a) + 8  [0x4]
    +     !   30 sort::hfedcba9876543210  (in volee-a) + 12  [0x5]
    +     !     10 memmove  (in libsystem) + 4  [0x6]
    +     30 __psynch_cvwait  (in libsystem) + 8  [0x7]
    50 Thread_2: tokio-runtime-worker
    + 50 thread_start  (in libsystem) + 8  [0x8]
    +   50 kevent  (in libsystem) + 8  [0x9]

Total number in stack (recursive counted multiple, when >=5):
"""


# The same program, sampled half as often.
HALF = "\n".join(
    __import__("re").sub(r"^(\s+[+! ]*)(\d+) ", lambda m: m[1] + str(int(m[2]) // 2) + " ", line)
    for line in SAMPLE.splitlines())


def rounded(sampled):
    total, within = sampled
    return round(total), {name: round(ms) for name, ms in within.items()}


def compared_by_path():
    """Whether `sample_table` puts on one line a function that two builds name differently."""
    names = ("_RNvMs1_NtCsdMnQgqpl0SX_12volee_daemon6digestNtB5_7Digests7advance",
             "_RNvMs1_NtCsbPyegvgnl3N_12volee_daemon6digestNtB5_7Digests7advance")
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "s")
        for side, name in zip(("before", "this-one"), names):
            for who in perf.PROGRAMS:
                with open("{}-{}-{}.txt".format(path, side, who), "w") as file:
                    file.write(SAMPLE.replace("snapshot", name))
        lines = perf.sample_table(path)
    rows = [line.split() for line in lines if "Digests::advance" in line]
    return (len(rows) == len(perf.PROGRAMS)
            and all(row == ["volee_daemon::digest::Digests::advance", "600.0", "600.0", "+0.0"]
                    for row in rows))


def set_aside(screens):
    """How many times `ready` typed the key that sets a window aside, on an interface that shows
    `screens` one after the other."""
    shown, typed = iter(screens), []

    class Bench:
        def screen(self):
            return next(shown)

        def tmux(self, *words):
            typed.append(words)

    with mock.patch.object(perf.time, "sleep", lambda _: None):
        perf.ready(Bench())
    return sum(words[-1] == "Escape" for words in typed)


def added_together():
    measures = {"work daemon cpu": ([10.0, 12.0], [9.0, 10.0]),
                "work children cpu": ([100.0, 100.0], [50.0, 50.0])}
    perf.together(measures)
    return measures[perf.TOGETHER]


def signal_alone():
    """What `compare` calls worse when only the instructions of the daemon doubled, and whether the
    table says that they did."""
    turns = iter([100.0, 200.0] * 2)
    with mock.patch.object(perf, "load", lambda *_, **__: (dict(
            GIVEN, **{"work daemon instructions": next(turns)}), 0.0)):
        runs, worse = perf.compare(("old", "new"), (4,), None, None, lambda _: None)
    lines = perf.table(runs, worse)
    return worse[4], any("worse, a signal" in line and "instructions" in line for line in lines)


def written_over(module):
    """`(function, argument)` for each argument a function of `module` gives to a loop as its
    variable: what the caller passed is lost from there on."""
    found = []
    for node in ast.walk(ast.parse(inspect.getsource(module))):
        if not isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            continue
        given = {one.arg for one in node.args.args + node.args.kwonlyargs}
        for loop in (one for one in ast.walk(node) if isinstance(one, ast.For)):
            names = {one.id for one in ast.walk(loop.target) if isinstance(one, ast.Name)}
            found.extend((node.name, name) for name in sorted(names & given))
    return found


def compared(loads, budget=perf.BUDGET, given=None):
    """`compare` on one size, with the memory each load of (before, this one) in turn gives."""
    memory, hooks = iter(loads), iter(given or [GIVEN["load hooks"]] * len(loads))
    with mock.patch.object(perf, "load", lambda *_, **__: (dict(
            GIVEN, **{"daemon memory end": next(memory), "load hooks": next(hooks)}), 0.0)):
        runs, worse = perf.compare(("old", "new"), (4,), None, None, lambda _: None, budget)
    return len(runs[4]["daemon memory end"][0]), worse[4]


def another_load():
    try:
        compared([30, 30, 31, 31], given=[100, 100, 100, 101])
    except perf.NotTheSameLoad:
        return True
    return False


def main():
    checks = [
        ("the slope is by the minute", abs(perf.slope([(0, 1), (60, 3), (120, 5)]) - 2) < 1e-9),
        ("twice as much is worse", perf.judge("work daemon cpu", [10, 11], [21, 22])[1]),
        ("one bad turn is not", not perf.judge("work daemon cpu", [10, 25], [20, 60])[1]),
        ("nor what nobody would notice", not perf.judge("work daemon cpu", [1, 1], [3, 3])[1]),
        ("nor a gain", not perf.judge("work daemon cpu", [21, 22], [10, 11])[1]),
        ("a slope is shown and never decides",
         not perf.judge("daemon memory slope", [1, 1], [90, 90])[1]),
        ("the same twice is enough", compared([30, 30, 31, 31]) == (2, [])),
        ("worse is measured once more", compared([30, 50, 30, 50, 30, 50])
         == (3, ["daemon memory end"])),
        ("and is not said when that turn denies it", compared([30, 50, 30, 50, 30, 29])
         == (3, [])),
        ("two binaries that were not given the same work are not compared", another_load()),
        ("a random load is the same for both",
         fakeclaude.tool_call(random.Random(5), 1) == fakeclaude.tool_call(random.Random(5), 1)),
        ("two calls that differ by the folder, the commit and a number are one kind",
         perfkit.kind(["git", "-C", "/private/tmp/volee-perf-work-ab12/project3-of-3-1", "diff",
                       "--numstat", "main...260050a8a9b53b9c00b3b170bdbd8ae5304e3195"])
         == perfkit.kind(["git", "-C", "/tmp/volee-perf-work-zz/project11-of-3-0", "diff",
                          "--numstat", "main...0c88c9389"])
         == "git -C <folder> diff --numstat main...<commit>"),
        ("the rise of the memory is the fitted line of the second half, not its two ends",
         abs(perf.rises([(n * 1000, 30.0 - n) for n in range(10)]
                        + [(10_000 + n * 1000, 20.0 + (5.0 if n == 9 else 0.01 * n))
                           for n in range(10)]) - 0.2778) < 0.001),
        ("a memory that rises by more than allowed is said missed, one under it held",
         (perf.memory_held(0.0201)[0], perf.memory_held(0.02)[0], perf.memory_held(-0.04)[0],
          "MISSED" in perf.memory_held(0.21)[1]) == (False, True, True, True)),
        ("the calls of each kind are added by program, the most added first",
         perf.count_table({4: ({"work": {"git a": 1.0, "/bin/ps b": 2.0}},
                               {"work": {"git a": 3.0, "/bin/ps b": 2.0}})})[3].split()
         == ["git", "a", "1.00", "3.00", "+2.00"]),
        ("a window that was not quiet names who had the machine, a quiet one names nobody",
         [line.strip() for line in perf.who_had_it([
             ("at rest", 0.10, ["9.0 1 calm"], ["9.0 1 calm"]),
             ("at work", 0.44, ["310.0 7 builder"], ["12.0 8 other"])])]
         == ["at work, others used 44%. The heaviest programs as it began (percent of one core, "
             "pid, command):", "310.0 7 builder", "and as it ended:", "12.0 8 other"]),
        ("the heaviest programs of the machine are read, ten at most",
         0 < len(perfkit.heaviest()) <= 10),
        ("the daemon and its programs are added turn by turn",
         added_together() == ([110.0, 112.0], [59.0, 60.0])),
        ("together they must be under the version before: as much is not under",
         [perf.judge(perf.TOGETHER, [100.0], [now], 40)[1] for now in (99.9, 100.0, 100.1)]
         == [False, True, True]),
        ("alone, the daemon or the interface may be a tenth over, or a little of one core",
         [perf.judge(name, [was], [now], size)[1] for name, was, now, size in (
             ("work daemon cpu", 95.2, 106.1, 40),       # +11 %, 1.1 % of a core: allowed at 40
             ("work interface cpu", 12.1, 14.5, 4),      # +20 %, 0.24 % of a core
             ("work interface cpu", 100.0, 109.0, 4),    # under a tenth
             ("work daemon cpu", 100.0, 135.0, 40),      # +35 %, 3.5 % of a core
             ("work interface cpu", 50.0, 61.0, 4))]     # +22 %, 1.1 % of a core with 4 agents
         == [False, False, False, True, True]),
        ("the little of one core allowed goes from 1 % with 4 agents to 3 % with 40",
         [round(perf.alone_least(size), 2) for size in (2, 4, 16, 40, 100)]
         == [10.0, 10.0, 16.67, 30.0, 30.0]),
        ("instructions that are worse are a signal: printed, and they fail nothing",
         signal_alone() == ([], True)),
        ("a sample counts where a program does something, once for a function that calls "
         "itself, and nothing where it waits",
         rounded(perf.on_processor(SAMPLE)) == (700, {
             ("start", "dyld"): 700, ("main", "volee-a"): 700, ("snapshot", "volee-a"): 600,
             ("sort", "volee-a"): 400, ("memmove", "libsystem"): 100})),
        ("a sample taken on a busy machine, which has half the samples, says the same times",
         rounded(perf.on_processor(SAMPLE.replace("every 1 millisecond", "slowly")))
         == rounded(perf.on_processor(HALF))),
        ("the same function has the same name in two builds, whatever hash each gives its "
         "crate, and a name that is not of Rust stays as it is",
         [perf.plain(name) for name in (
             "_RNvMs1_NtCsdMnQgqpl0SX_12volee_daemon6digestNtB5_7Digests7advance",
             "_RNvMs1_NtCsbPyegvgnl3N_12volee_daemon6digestNtB5_7Digests7advance",
             "sqlite3Reprepare", "???")]
         == ["volee_daemon::digest::Digests::advance"] * 2 + ["sqlite3Reprepare", "???"]),
        ("two samples are compared by the path of a function, not by its name in each binary",
         compared_by_path()),
        ("a window volee opened by itself over the tree is set aside before anything is "
         "measured, and nothing is typed when there is none",
         (set_aside(["agent-1 " + perf.ASIDE] * 2 + ["agent-1"] * 9),
          set_aside(["agent-1"] * 9)) == (2, 0)),
        # `load` is replaced in these checks: a loop that wrote over its argument `who` ended a
        # real measure on an error that none of them saw.
        ("no function of the measure writes over one of its arguments in a loop",
         written_over(perf) + written_over(perfkit) == []),
    ]
    with mock.patch.object(perf, "load", lambda *_, **__: ({}, 0.9)):
        try:
            perf.compare(("old", "new"), (4,), None, None, lambda _: None)
            checks.append(("a busy machine concludes nothing", False))
        except perf.TooBusy:
            checks.append(("a busy machine concludes nothing", True))
    for what, passed in checks:
        print("{} {}".format("PASS" if passed else "FAIL", what))
    return 0 if all(passed for _, passed in checks) else 1


if __name__ == "__main__":
    sys.exit(main())
