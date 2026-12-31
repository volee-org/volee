"""Several journeys at a time, for `run.py --lanes N`. Not a journey.

A lane plays one journey at a time, the longest that is left, on copies of the sandbox
repositories made for it: no lane waits for the lock of another, and whatever volee finds in a
repository is that journey's own. What a journey says goes to a file of its own.

What journeys share all the same, and what becomes of it:

- **the sandbox repositories** and their locks: a fresh copy for each journey of a lane, and the
  fence hides those of the others;
- **the hook port**: each lane takes it in a range of its own (`journey.free_port`);
- **the binary**: built once, before the lanes, and only read;
- **the processes of the machine**: a journey knows its own by the folder of its run, its
  configuration or its tmux server, and the fence refuses a signal to any other, one of
  another lane included;
- **`/tmp/cc-daemon-<uid>`**: a folder for each run, by the key of its configuration, and the fence
  hides the others;
- **the guard of the person's account**: one for each journey, as strict as ever, and what the
  system refused is told with the tag of its run. Without a fence it compares before and after,
  and could not tell the lanes apart: there everything runs alone;
- **tmux, tuios, herdr**: private servers named after the run; **the clipboard, the browser, the
  sound**: files of the run;
- **the test account**: one login for all, whose limits the lanes reach together: each journey says
  the errors it answered, green or not, and the summary names them;
- **the processor**: what measures it, or a time a person waits, runs alone (`ALONE`).

A journey that fails in a lane is played again alone, in the sandbox repositories themselves, as a
run without lanes does. Red, it is a failure. Green, it is said to be sensitive to lanes: the
journey may be, and so may volee, whose own race shows only on a loaded machine. Both outputs stay,
to be read before a release.
"""
import collections
import json
import os
import re
import shutil
import signal
import subprocess
import tempfile
import threading
import time

import fence
import journey as J
import ours

HERE = os.path.dirname(os.path.abspath(__file__))
# How long each took, in seconds: only the order comes from it. A run writes what it measured in
# its own folder, in the same form.
DURATIONS = os.path.join(HERE, "durations.json")
UNKNOWN = 120

# What never runs beside another one, and why.
ALONE = {
    "animations": "it measures the processor volee takes",
    "many-worktrees": "it wants the first rows within a second",
    "command-hooks": "it measures what a hook costs",
    "older-daemon": "it builds a second volee",
    "stale-window": "it builds a second volee",
}
# Those of ALONE that are alone for the second volee they build, and for nothing else: given one
# that is built already (`Older`), they play in a lane as any other.
BUILDS = ("older-daemon", "stale-window")
OLDER = "VOLEE_JOURNEY_OLDER"
# How many compilers build it while the lanes play: three lanes went on as fast beside a build of
# three (README, 2026-12-28).
BUILD_JOBS = 3


class Older:
    """The older volee two journeys need, built once while the lanes play the first journeys: they
    are the shortest but a few, so they come last, and the lane that reaches one waits for the build."""

    def __init__(self, build, say=print):
        self.build = build
        self.say = say
        self.path = None
        self.seconds = 0.0
        self.thread = threading.Thread(target=self._build, daemon=True)

    def _build(self):
        started = time.time()
        try:
            self.path = self.build()
        except (SystemExit, OSError, subprocess.SubprocessError) as error:
            self.say("  the older volee could not be built: {}".format(error), flush=True)
        self.seconds = time.time() - started

    def start(self):
        self.say("  the older volee of {} is built beside the lanes".format(" and ".join(BUILDS)), flush=True)
        self.thread.start()

    def of(self, name):
        """What the journey `name` gets in its environment. Waits for the build."""
        if name not in BUILDS:
            return {}
        self.thread.join()
        if not self.path:
            raise OSError("the older volee could not be built")
        return {OLDER: self.path}

Job = collections.namedtuple("Job", "name turn")
# `taken`: neither red nor green, and why, as the word of `J.NEITHER`: it was not played, the address
# of one of its sessions being somebody's, or not proven, the automatic check of Claude Code having
# stopped its agent. Empty for a play that is green or red.
Played = collections.namedtuple("Played", "job passed seconds lane log taken", defaults=("",))


def durations():
    return json.loads(J.read_text(DURATIONS) or "{}")


def shared_out(jobs, known, alone):
    """What the lanes take, the longest first, and what then runs alone, in the order given."""
    lanes = [job for job in jobs if job.name not in alone]
    return (sorted(lanes, key=lambda job: -known.get(job.name, UNKNOWN)),
            [job for job in jobs if job.name in alone])


def copy_sandboxes(names, source, folder):
    """Copies of the repositories `names`: their `main`, no worktree, and no remote, which would
    be the one copied. The links git keeps to a worktree are paths: copied as they are, they would
    lead to the worktrees of the original."""
    for name in names:
        origin, copy = os.path.join(source, name), os.path.join(folder, name)
        if not os.path.isdir(os.path.join(origin, ".git")):
            continue  # The journey that needs it says so.
        for command in (["git", "clone", "--quiet", "--no-hardlinks", "--branch", "main", origin, copy],
                        ["git", "-C", copy, "remote", "remove", "origin"]):
            subprocess.run(command, check=True, stdin=subprocess.DEVNULL)
        exclude = os.path.join(origin, ".git", "info", "exclude")
        if os.path.exists(exclude):
            shutil.copyfile(exclude, os.path.join(copy, ".git", "info", "exclude"))


def sandboxes_of(paths):
    """The sandbox repositories the journeys name: a journey may look at those it does not use."""
    found = {"alpha", "beta", "gamma"}
    for path in paths:
        found.update(re.findall(r'\bsandbox="([^"]+)"', J.read_text(path) or ""))
    return sorted(found)


class Lanes:
    """One run. `command(name)` gives the words that play a journey."""

    def __init__(self, count, command, out, sandboxes=(), say=print, older=None):
        self.older = older
        self.count = count
        self.command = command
        self.out = out
        self.sandboxes = sandboxes
        self.say = say
        self.lock = threading.Lock()
        self.queue = []
        self.children = {}  # What plays now: job -> Popen.
        self.played = []
        self.stopping = False
        self.load = 0.0
        self.root = None

    # ---- one journey -----------------------------------------------------------------------

    def play(self, job, lane=None, again=False):
        """Plays a journey, in the lane `lane` or alone, and returns what became of it. Played
        `again`, it says so in another file."""
        log = os.path.join(self.out, "{}{}{}.log".format(
            job.name, "" if job.turn == 1 else "-{}".format(job.turn), ".alone" if again else ""))
        env, folder = dict(os.environ), None
        started = time.time()
        try:
            with open(log, "w", encoding="utf-8") as output:
                if lane:
                    folder = tempfile.mkdtemp(prefix="{}-".format(lane), dir=self.root)
                    copy_sandboxes(self.sandboxes, J.SANDBOXES, folder)
                    env.update(VOLEE_JOURNEY_LANE=str(lane), VOLEE_JOURNEY_SANDBOXES=folder)
                if self.older:
                    env.update(self.older.of(job.name))
                    # The seconds of a journey are its own: not what it waited for that build.
                    started = time.time()
                with self.lock:
                    if self.stopping:
                        return None
                    # A session of its own: ctrl+c comes to the runner alone, which passes it on once.
                    child = subprocess.Popen(self.command(job.name), env=env, stdout=output,
                                             stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                                             start_new_session=True)
                    self.children[job] = child
                where = "lane {}".format(lane) if lane else "alone"
                self.say("  start  {:<26} {}".format(job.name, where), flush=True)
                status = child.wait()
            seconds = time.time() - started
            self.say("  {}   {:<26} {}, {:.0f} s".format(
                "PASS" if status == 0 else J.NEITHER.get(status, "FAIL"), job.name, where, seconds), flush=True)
            return Played(job, status == 0, seconds, lane, log, J.NEITHER.get(status, ""))
        finally:
            with self.lock:
                self.children.pop(job, None)
            if folder:
                shutil.rmtree(folder, ignore_errors=True)

    def _lane(self, number):
        while True:
            with self.lock:
                if self.stopping or not self.queue:
                    return
                job = self.queue.pop(0)
            try:
                done = self.play(job, number)
            except (OSError, subprocess.SubprocessError) as error:
                self.say("  FAIL   {:<26} lane {}: {}".format(job.name, number, error), flush=True)
                done = Played(job, False, 0, number, None)
            if done:
                with self.lock:
                    self.played.append(done)

    # ---- the whole run -----------------------------------------------------------------------

    def stop(self, _number=None, _frame=None):
        """Ctrl+c: nothing more starts, and each journey that plays is told once, as ctrl+c in its
        own terminal would, and cleans up."""
        # Not under the lock: the handler runs in the main thread, which may hold it.
        if self.stopping:
            self.say("  already stopping: each journey removes what it made", flush=True)
            return
        self.stopping = True
        self.say("  stopping: each journey removes what it made", flush=True)

    def _wait(self, threads):
        """Waits for them, notes the load of the machine, and passes ctrl+c on."""
        told = set()
        while any(thread.is_alive() for thread in threads):
            threads[0].join(0.5) if threads[0].is_alive() else time.sleep(0.2)
            self.load = max(self.load, os.getloadavg()[0])
            if self.stopping:
                with self.lock:
                    children = list(self.children.values())
                for child in children:
                    if child.pid not in told:
                        told.add(child.pid)
                        ours.send(child, signal.SIGINT)

    def _alone(self, jobs, again=False):
        """Plays each by itself, and returns what became of them."""
        done = []
        for job in jobs:
            if self.stopping:
                break
            def play(one=job):
                try:
                    done.append(self.play(one, again=again))
                except (OSError, subprocess.SubprocessError) as error:
                    self.say("  FAIL   {:<26} alone: {}".format(one.name, error), flush=True)
                    done.append(Played(one, False, 0, None, None))
            thread = threading.Thread(target=play)
            thread.start()
            self._wait([thread])
        return [one for one in done if one]

    def run(self, jobs, known, alone):
        """Plays them all. Returns [(Played, its second play alone or None)]."""
        self.queue, last = shared_out(jobs, known, alone)
        self.root = os.path.realpath(tempfile.mkdtemp(prefix="vj-lanes-", dir="/tmp"))
        if self.older:
            self.older.start()
        before = {number: signal.signal(number, self.stop)
                  for number in (signal.SIGINT, signal.SIGTERM)}
        try:
            threads = [threading.Thread(target=self._lane, args=(number,))
                       for number in range(1, self.count + 1)]
            for thread in threads:
                thread.start()
            self._wait(threads)
            played = list(self.played)
            played += self._alone(last)
            # Red in its lane, or neither red nor green wherever it played: once more.
            again = self._alone([one.job for one in played if not one.passed and (one.lane or one.taken)],
                                again=True)
            second = {one.job: one for one in again}
            return [(one, second.get(one.job)) for one in played]
        finally:
            for number, handler in before.items():
                signal.signal(number, handler)
            shutil.rmtree(self.root, ignore_errors=True)


def summary(jobs, results, stopped, times=None):
    """The lines of the end, and whether everything passed. The last ones are those to act on."""
    lines, passed, seen, sensitive, account, taken, checked = [], not stopped, set(), [], [], [], []
    played, proven = J.NEITHER[J.NOT_PLAYED], J.NEITHER[J.NOT_PROVEN]
    for one, again in results:
        seen.add(one.job)
        good = one.passed or bool(again and again.passed)
        passed = passed and good
        where = "lane {}".format(one.lane) if one.lane else "alone"
        # Neither red nor green: no play of it went to its end with addresses of its own, or with
        # an agent that the automatic check of Claude Code let work.
        never = not good and (again or one).taken
        line = "{} {} (run {}, {:.0f} s, {})".format("PASS" if good else never or "FAIL",
                                                     one.job.name, one.job.turn, one.seconds, where)
        if played in (one.taken, again and again.taken):
            taken.append(one.job.name)
        if proven in (one.taken, again and again.taken):
            checked.append(one.job.name)
        if again and again.passed and not one.taken:
            sensitive.append(one.job.name)
        for log in (one.log, again and again.log):
            told = [text for text in (J.read_text(log) or "").splitlines() if J.ACCOUNT in text] if log else []
            if told:
                account.append("{} ({}): {}".format(one.job.name, len(told), told[0].strip()))
        if again:
            line += (": it was not played, an address being taken, and it passed alone in {:.0f} s"
                     if again.passed and one.taken == played
                     else ": it was not proven, the check of Claude Code having stopped its agent, and it "
                          "passed alone in {:.0f} s" if again.passed and one.taken == proven
                     else ": sensitive to lanes, it failed in its lane and passed alone in {:.0f} s" if again.passed
                     else ": an address was taken again alone, after {:.0f} s" if again.taken == played
                     else ": the check of Claude Code stopped its agent again alone, after {:.0f} s"
                     if again.taken == proven
                     else ": failed again alone, in {:.0f} s").format(again.seconds)
        lines.append(line)
        lines += ["     " + log for log in ([one.log] if not one.passed else [])
                  + ([again.log] if again else []) if log]
    for job in jobs:
        if job not in seen:
            passed = False
            lines.append("NOT RUN {} (run {}: the run was stopped)".format(job.name, job.turn))
    if times:
        lines.append(times)
    if account:
        lines += ["errors of the test account, in {} journeys:".format(len(account))]
        lines += ["     " + what for what in account]
    if taken:
        lines.append("{} met an address that was somebody's ({}): see `{}` in their output".format(
            len(taken), ", ".join(taken), J.TAKEN.strip()))
    if checked:
        lines.append("{} had an agent that the check of Claude Code stopped ({}): see `{}` in their "
                     "output".format(len(checked), ", ".join(checked), J.CHECKED.strip()))
    if sensitive:
        lines.append("{} sensitive to lanes: read their output before you release ({})".format(
            len(sensitive), ", ".join(sensitive)))
    return lines, passed


def why_not(fenced=None):
    """Why nothing may run beside another one here, or None."""
    if not (fence.available() if fenced is None else fenced):
        return ("this system has no fence, and without it the guard of the person's account "
                "cannot tell the lanes apart")
    return None


def main(count, names, repeat, command, paths, rex, build_older=None):
    """What `run.py --lanes` does once the binary is there. Returns whether all passed. `build_older`
    builds the older volee of `BUILDS` and returns its path: with it, they play in a lane."""
    why = why_not()
    if why:
        print("one journey at a time: " + why, flush=True)
    older = None
    if build_older and not why and set(names) & set(BUILDS) and not os.environ.get(OLDER):
        older = Older(build_older)
    alone = dict({name: reason for name, reason in ALONE.items() if not (older and name in BUILDS)},
                 **{name: why or "it opens panes in Rex, outside the fence"
                    for name in names if why or rex(name)})
    out = os.path.join(J.REPOSITORY, "target", "journeys", time.strftime("%Y-%m-%d-%H%M%S"))
    os.makedirs(out)
    jobs = [Job(name, turn) for turn in range(1, repeat + 1) for name in names]
    lanes = Lanes(count, command, out, sandboxes_of(paths), older=older)
    known = durations()
    print("{} journeys, {} lanes; what each says is in {}".format(len(jobs), count, out), flush=True)
    started = time.time()
    results = lanes.run(jobs, known, alone)
    wall = time.time() - started
    lines, passed = summary(
        jobs, results, lanes.stopping, "{:.0f} min in all, for {:.0f} min of journeys; the load of the "
        "machine went up to {:.0f}".format(wall / 60, sum(one.seconds for one, _ in results) / 60, lanes.load)
        + ("; the older volee was built beside the lanes in {:.0f} s".format(older.seconds) if older else ""))
    measured = {one.job.name: round(one.seconds) for one, _ in results if one.passed}
    J.write_text(os.path.join(out, "durations.json"),
                 json.dumps(dict(known, **measured), indent=0, sort_keys=True) + "\n")
    J.write_text(os.path.join(out, "summary.txt"), "\n".join(lines) + "\n")
    print("\n===== summary")
    for line in lines:
        print(line)
    return passed
