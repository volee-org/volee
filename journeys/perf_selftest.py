"""What `perf.py` concludes from invented measures. Starts nothing: `python3 journeys/perf_selftest.py`."""
import random
import sys
from unittest import mock

import fakeclaude
import perf


def compared(loads, budget=perf.BUDGET):
    """`compare` on one size, with the memory each load of (before, this one) in turn gives."""
    given = iter(loads)
    with mock.patch.object(perf, "load", lambda *_: ({"daemon memory end": next(given)}, 0.0)):
        runs, worse = perf.compare(("old", "new"), (4,), None, None, lambda _: None, budget)
    return len(runs[4]["daemon memory end"][0]), worse[4]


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
        ("a random load is the same for both",
         fakeclaude.tool_call(random.Random(5), 1) == fakeclaude.tool_call(random.Random(5), 1)),
    ]
    with mock.patch.object(perf, "load", lambda *_: ({}, 0.9)):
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
