"""Where the time of a gate went, read from what a run with lanes printed. Not a journey: it
plays nothing, and reads only.

    python3 journeys/gate_time.py <folder or log> [...]     a table for each run, and the whole
    python3 journeys/gate_time.py --top 10 <folder>         the journeys that cost most
    python3 journeys/gate_time.py --sleeps                  the fixed sleeps written in each journey
    python3 journeys/gate_time.py --checks <folder> [...]   the checks and the seconds of each journey
    python3 journeys/gate_time.py --waits <folder> [...]    the longest waits before a check, of all journeys

`--checks` reads the folders where a run with lanes keeps what each journey said
(`target/journeys/<date>/`): how many checks each made, how many passed, in how many seconds. Given
two sets of folders around `--against`, it names every journey whose number of checks moved.

A folder is one gate: every `*.log` in it that holds the lines of `run.py --lanes`, and its
`times.txt` when it has one (`<what> start HH:MM:SS`, `<what> end HH:MM:SS`), which gives the time
on the clock, the build and what was lost between two passes.

A lane plays its journeys one after the other, so the lines `start` and `PASS ... N s` are enough
to say when each lane ended: the lanes that ended before the last one stood idle.
"""
import argparse
import collections
import glob
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))

HEAD = re.compile(r"^(\d+) journeys, (\d+) lanes; what each says is in (\S+)")
ENDED = re.compile(r"^  (PASS|FAIL|NOT PLAYED|NOT PROVEN)\s+(\S+)\s+(?:lane (\d+)|alone)(?:, (\d+) s|: .*)$")
WHOLE = re.compile(r"^(\d+) min in all, for (\d+) min of journeys; the load of the machine went up to (\d+)")
CLOCK = re.compile(r"^(.+?) (start|end) (\d\d):(\d\d):(\d\d)$")
BUILT = re.compile(r"Finished `release` profile .* in (?:(\d+)m )?(\d+)s")
SLEEP = re.compile(r"time\.sleep\((\d+(?:\.\d+)?)\)")
WAITED = re.compile(r"^waited: (\d+) s before: (.*)$")
CHECKS = re.compile(r"^(\S+): (\d+)/(\d+) checks passed in (\d+) s")

Play = collections.namedtuple("Play", "name passed lane seconds")


class Run:
    """One `run.py --lanes`: what it played, in the order it ended."""

    def __init__(self, path):
        self.path = path
        self.lanes = 0
        self.plays = []
        self.minutes = None  # As the run said it: (in all, of journeys, load).
        self.built = None    # Seconds of the build it made itself, when it made one.
        with open(path, encoding="utf-8", errors="replace") as file:
            inside = False
            for line in file:
                line = line.rstrip("\n")
                head = HEAD.match(line)
                if head:
                    inside, self.lanes = True, int(head.group(2))
                    continue
                built = BUILT.search(line)
                if built and not inside:
                    self.built = int(built.group(1) or 0) * 60 + int(built.group(2))
                if not inside:
                    continue  # The self-test of the harness prints summaries of its own.
                ended = ENDED.match(line)
                if ended:
                    self.plays.append(Play(ended.group(2), ended.group(1) == "PASS",
                                           int(ended.group(3) or 0), int(ended.group(4) or 0)))
                whole = WHOLE.match(line)
                if whole:
                    self.minutes = tuple(int(number) for number in whole.groups())

    def parts(self):
        """The seconds of each part of the run, and the plays of each."""
        in_lane = [play for play in self.plays if play.lane]
        seen = {play.name for play in in_lane}
        # Alone and never in a lane: the runner plays it so by design. Alone after a lane: again.
        design = [play for play in self.plays if not play.lane and play.name not in seen]
        again = [play for play in self.plays if not play.lane and play.name in seen]
        each = collections.defaultdict(int)
        for play in in_lane:
            each[play.lane] += play.seconds
        longest = max(each.values(), default=0)
        return {
            "lanes": longest,
            "idle": sum(longest - seconds for seconds in each.values())
                    + longest * max(0, self.lanes - len(each)),
            "each": dict(sorted(each.items())),
            "design": sum(play.seconds for play in design),
            "again": sum(play.seconds for play in again),
            "red first": sum(play.seconds for play in in_lane if not play.passed),
            "journeys": sum(play.seconds for play in self.plays),
            "count": len(seen) + len(design),
            "played again": [play.name for play in again],
        }


def clock(path):
    """What `times.txt` says: {what: (start, end)} in seconds of the day, in the order written."""
    found = collections.OrderedDict()
    try:
        with open(path, encoding="utf-8") as file:
            for line in file:
                told = CLOCK.match(line.strip())
                if told:
                    what, edge = told.group(1), told.group(2)
                    at = int(told.group(3)) * 3600 + int(told.group(4)) * 60 + int(told.group(5))
                    found.setdefault(what, [None, None])[0 if edge == "start" else 1] = at
    except FileNotFoundError:
        pass
    return found


def minutes(seconds):
    return "{:6.1f}".format(seconds / 60)


def runs_of(path):
    """The runs of a folder, in the order they were played, or the one of a file."""
    paths = sorted(glob.glob(os.path.join(path, "*.log")), key=os.path.getmtime) if os.path.isdir(path) else [path]
    return [run for run in (Run(one) for one in paths) if run.plays]


def table(path, say=print):
    """Prints where the time of one gate went. Returns its plays."""
    runs = runs_of(path)
    times = clock(os.path.join(path, "times.txt")) if os.path.isdir(path) else {}
    say("\n== {}".format(path))
    if not runs:
        say("no run with lanes in there")
        return []
    say("{:<14}{:>5} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7}".format(
        "run", "n", "clock", "lanes", "alone", "again", "other", "idle", "sum"))
    total = collections.Counter()
    plays = []
    for run in runs:
        part = run.parts()
        name = os.path.splitext(os.path.basename(run.path))[0]
        edges = times.get(name) or (times.get("start", [None])[0], times.get("end", [None, None])[1])
        if None not in edges:
            wall = (edges[1] - edges[0]) % 86400
        elif run.minutes:
            wall = run.minutes[0] * 60 + (run.built or 0)
        else:
            wall = part["lanes"] + part["design"] + part["again"]
        # What is neither a journey nor a wait for one: the self-test, a build made by the run, the
        # copies of the sandbox repositories between two journeys of a lane.
        other = wall - part["lanes"] - part["design"] - part["again"]
        say("{:<14}{:>5} {} {} {} {} {} {} {}".format(
            name[:14], part["count"], minutes(wall), minutes(part["lanes"]), minutes(part["design"]),
            minutes(part["again"]), minutes(other), minutes(part["idle"]), minutes(part["journeys"])))
        total.update(count=part["count"], wall=wall, lanes=part["lanes"], design=part["design"],
                     again=part["again"], other=other, idle=part["idle"], journeys=part["journeys"],
                     red=part["red first"])
        if run.built:
            total["built inside"] += run.built
        plays += run.plays
        if part["played again"]:
            say("{:<14}played twice: {}".format("", ", ".join(part["played again"])))
        say("{:<14}the lanes ended after {} min".format("", ", ".join(
            "{:.1f}".format(seconds / 60) for seconds in part["each"].values())))
    say("{:<14}{:>5} {} {} {} {} {} {} {}".format(
        "all", total["count"], minutes(total["wall"]), minutes(total["lanes"]), minutes(total["design"]),
        minutes(total["again"]), minutes(total["other"]), minutes(total["idle"]), minutes(total["journeys"])))
    starts = [edges[0] for edges in times.values() if edges[0] is not None]
    ends = [edges[1] for edges in times.values() if edges[1] is not None]
    if starts and ends:
        whole = (max(ends) - min(starts)) % 86400
        say("on the clock, from the first start to the last end: {:.1f} min, of which {:.1f} are in no "
            "run (a build before them, and what waits between two)".format(whole / 60, (whole - total["wall"]) / 60))
    if total["built inside"]:
        say("a build made by a run itself: {:.1f} min, counted in `other`".format(total["built inside"] / 60))
    say("first plays that ended red in a lane: {:.1f} min of journeys, then played `again`".format(total["red"] / 60))
    say("minutes. clock: the run from start to end. lanes: until the last lane ended. alone: what the "
        "runner plays alone by design. again: what was red in its lane, played a second time alone. "
        "other: neither (self-test, build, copies). idle: lane-minutes a lane stood with nothing to play. "
        "sum: every play added up.")
    return plays


def top(plays, count, say=print):
    """The journeys that cost most, every play of each added up."""
    cost, times = collections.Counter(), collections.defaultdict(list)
    for play in plays:
        cost[play.name] += play.seconds
        times[play.name].append("{}{}{}".format(play.seconds, "" if play.passed else " red",
                                                "" if play.lane else " alone"))
    whole = sum(cost.values()) or 1
    say("\nthe {} that cost most, of {:.0f} min of journeys:".format(count, whole / 60))
    running = 0
    for name, seconds in cost.most_common(count):
        running += seconds
        say("  {:<26} {:>5} s  {:>4.1f} %  ({})".format(name, seconds, 100 * seconds / whole, ", ".join(times[name])))
    say("  together {:.0f} min, {:.0f} % of all".format(running / 60, 100 * running / whole))


def sleeps(say=print, least=5):
    """The fixed sleeps written in each journey: a floor when one is in a loop, and too much when one
    is in a branch nobody takes. It tells where to read, and proves nothing."""
    found = []
    for path in sorted(glob.glob(os.path.join(HERE, "*.py"))):
        with open(path, encoding="utf-8") as file:
            long = [float(number) for number in SLEEP.findall(file.read()) if float(number) >= least]
        if long:
            found.append((sum(long), os.path.basename(path), long))
    say("\nfixed sleeps of {} s or more, as written (not as played):".format(least))
    for whole, name, long in sorted(found, reverse=True):
        say("  {:<28} {:>5.0f} s  ({})".format(name, whole, ", ".join("{:g}".format(one) for one in long)))


def checks(folders):
    """{journey: (passed, made, seconds)} of its last green play in these folders, or else of its
    last play: a journey that a failed `require` ended made fewer checks than it has."""
    found = {}
    for folder in folders:
        for path in sorted(glob.glob(os.path.join(folder, "*.log")), key=os.path.getmtime):
            with open(path, encoding="utf-8", errors="replace") as file:
                for line in file:
                    told = CHECKS.match(line)
                    if told:
                        one = (int(told.group(2)), int(told.group(3)), int(told.group(4)))
                        if one[0] == one[1] or told.group(1) not in found or found[told.group(1)][0] != found[told.group(1)][1]:
                            found[told.group(1)] = one
    return found


def waits(folders, most=40, say=print):
    """The longest waits before a check, as each journey said them at its end (`journey.waits`)."""
    found, whole = [], 0
    for folder in folders:
        for path in sorted(glob.glob(os.path.join(folder, "*.log"))):
            with open(path, encoding="utf-8", errors="replace") as file:
                for line in file:
                    told = WAITED.match(line)
                    if told:
                        found.append((int(told.group(1)), os.path.basename(path)[:-len(".log")], told.group(2)))
                    told = CHECKS.match(line)
                    if told:
                        whole += int(told.group(4))
    said = sum(seconds for seconds, _, _ in found)
    say("\nthe {} longest waits before a check; all those said add up to {:.1f} min of {:.1f} min of journeys:".format(
        min(most, len(found)), said / 60, whole / 60))
    for seconds, name, what in sorted(found, reverse=True)[:most]:
        say("  {:>4} s  {:<24} {}".format(seconds, name, what[:100]))


def compare(before, after, say=print):
    """Prints the checks and the seconds of each journey, and returns whether no journey that is in
    both made fewer checks, or was red, after."""
    same = True
    say("\n{:<28}{:>9}{:>7}{}".format("journey", "checks", "s", "" if after is None else "{:>12}{:>7}".format("checks", "s")))
    for name in sorted(set(before) | set(after or {})):
        one, two = before.get(name), (after or {}).get(name)
        line = "{:<28}".format(name)
        line += "{:>9}{:>7}".format("{}/{}".format(*one[:2]), one[2]) if one else "{:>16}".format("-")
        if after is not None:
            line += "{:>12}{:>7}".format("{}/{}".format(*two[:2]), two[2]) if two else "{:>19}".format("-")
            if one and two and (two[1] != one[1] or two[0] != two[1]):
                same = False
                line += "   <- " + ("red" if two[0] != two[1] else "the number of checks moved")
        say(line)
    for what, found in (("before", before), ("after", after)) if after is not None else (("in all", before),):
        say("{}: {} journeys, {} checks, {:.1f} min".format(
            what, len(found), sum(one[1] for one in found.values()), sum(one[2] for one in found.values()) / 60))
    return same


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("paths", nargs="*", help="a gate folder, or the output of one run")
    parser.add_argument("--top", type=int, default=10, metavar="N", help="how many of the costliest to name")
    parser.add_argument("--sleeps", action="store_true", help="the fixed sleeps written in the journeys")
    parser.add_argument("--checks", nargs="+", metavar="FOLDER", help="the checks of each journey in these folders")
    parser.add_argument("--waits", nargs="+", metavar="FOLDER", help="the longest waits before a check, in these folders")
    parser.add_argument("--against", nargs="+", metavar="FOLDER", help="with --checks: the folders of a later run")
    args = parser.parse_args()
    if not args.paths and not args.sleeps and not args.checks and not args.waits:
        parser.error("a gate folder, a log, --checks, --waits or --sleeps")
    if args.against and not args.checks:
        parser.error("--against compares with --checks")
    if args.waits:
        waits(args.waits)
    if args.checks:
        same = compare(checks(args.checks), checks(args.against) if args.against else None)
        if not same:
            sys.exit(1)
    for path in args.paths:
        plays = table(path)
        if plays:
            top(plays, args.top)
    if args.sleeps:
        sleeps()
    sys.exit(0)


if __name__ == "__main__":
    main()
