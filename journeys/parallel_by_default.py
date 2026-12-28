"""How a coordinator and a lead share the work when the person did not say how (ADR 0070).

Real agents, judged only on what is launched and when, never on a word of theirs. The person
gives an objective, as they would, and says nothing of how to work, but in `one`:
- cut: three parts that do not block each other, in one repository. Several workers, the second
  launched before the first ended its turn.
- simple: one part. One worker, and no coordinator under a lead.
- needs: two parts that do not block each other, one much longer, and a third that needs the
  short one. The first two overlap; the third starts once the short one is on the branch of its
  mission, and before the long one is finished. One worker that has the short one and the third in one
  task blocks nobody either: it is counted apart, as chained.
- one: the three parts of `cut`, and "one agent only" from the person. One worker.
- many: six parts, each a small task as people give them, with cases and errors to test. Several
  workers, and never more than three at once: nobody gives a yes here.
A lead is right in two ways: several missions of one worker, or one mission whose coordinator
launches several. The workers under it are counted, whichever it chose.

A coordinator has the model volee gives it by itself; a lead, for which volee chooses none, has
the same (opus, medium). The model that ran is read in the transcript. Workers are haiku. The
checks of a part take 45 s, so that an overlap means something, and those of the long one 200 s.
Every run has its own repository and a daemon that knows nothing of the run before. A run ends
once what it is judged on is known. One whose launches Claude Code's auto mode refused, with nothing
launched, says nothing of how the work is shared: it is counted apart, and always shown.

The script is not in the release gate: it takes about an hour, on opus, and says how a model reads
the instructions. It says the same of a volee without these instructions, where it is expected to
fail: the table at the end is what to compare. VOLEE_JOURNEY_PROOFS=<folder> keeps the transcripts,
where the agent says why it cut the work or not. VOLEE_JOURNEY_LANE=1, 2... plays several at a time.

    python3 journeys/parallel_by_default.py --volee <binary>
    CASES=needs,simple ROLES=coordinator REPEAT=1 python3 journeys/parallel_by_default.py --volee <binary>
"""
import json
import os
import re
import sqlite3
import time
from datetime import datetime

import journey as J
from common import SILENT, listed, state

ROLES = "coordinator,lead"
CASES = {"coordinator": ["cut", "simple", "needs", "one", "many"], "lead": ["cut", "simple"]}
BOSS_MODEL = ["--model", "opus", "--effort", "medium"]
WORKERS = ["--worker-model", "haiku", "--worker-effort", "low"]

# What the person asks for, by the file it makes.
PARTS = {
    "shipping/cost.py": "`cost(grams)`: 4.90 up to 500 grams, 7.90 above",
    "billing/vat.py": "`vat(amount)`: 20 % of the amount, rounded to cents",
    "search/slug.py": "`slug(title)`: the title in lower case, its words joined with `-`",
    "stock/level.py": "`level(count)`: `out` for 0, `low` under 10, else `ok`",
    "mail/greeting.py": "`greeting(name)`: `Hello <name>,`, and `Hello,` without a name",
    "orders/total.py": "`total(prices)`: the sum of the prices plus its VAT, computed with the "
                       "function of `billing/vat.py`",
}
# Six lines each are quickly written by one agent: the parts of `many` are real small tasks.
TASKS = {
    "shipping/cost.py": "`cost(grams, country)`: France, Belgium and the other countries of the "
                        "European Union have each their price at 500 g, 2 kg and 10 kg (choose "
                        "them, in a table at the top); heavier, a negative weight or another "
                        "country is a `ValueError` that says which",
    "billing/vat.py": "`vat(lines)`: lines of (amount, rate) with the rates 20, 10, 5.5 and 2.1; it "
                      "returns the VAT of each rate and the total, rounded to cents half up, and "
                      "refuses another rate",
    "search/slug.py": "`slug(title, taken)`: lower case, no accents, words joined with `-`, no "
                      "punctuation, 60 characters at most without cutting a word, and `-2`, `-3` "
                      "when it is in `taken`",
    "stock/level.py": "`levels(moves)`: the stock of each product from a list of (day, product, "
                      "quantity) in any order, the days on which one was out, and a `ValueError` "
                      "when one goes below zero",
    "mail/greeting.py": "`greeting(person, hour, language)`: French and English, morning, "
                        "afternoon and evening, a title when there is one, the first name or the "
                        "last name, and what is said when neither is known",
    "accounts/iban.py": "`check(iban)`: spaces and case do not matter, the length of France, "
                        "Belgium, Germany and Spain, the control digits (modulo 97), and a reason "
                        "for each refusal",
}
CUT = ["shipping/cost.py", "billing/vat.py", "search/slug.py"]
LONG, SHORT, NEEDS = "stock/level.py", "billing/vat.py", "orders/total.py"
OBJECTIVES = {
    "cut": CUT,
    "simple": ["billing/vat.py"],
    "needs": [LONG, SHORT, NEEDS],
    "one": CUT,
    "many": list(TASKS),
}
CHECK_SECONDS, LONG_SECONDS = 45, 200
CHECK = """#!/bin/sh
# The checks of one folder: sh check.sh <folder>
set -e
cd "$(dirname "$0")/$1"
sleep "$(cat .seconds)"
PYTHONPATH=.. python3 -m unittest -q
"""
README = """# {name}

One folder for each function, with its test beside it (`test_*.py`, unittest).

`sh check.sh <folder>` runs the checks of a folder. They take about a minute, and a few minutes
in `stock`: run them in the foreground and give the command ten minutes. The checks of different
folders do not hinder each other.
"""
RESTING = ("idle", "done", "needs-input", "stopped", "ended", "lost", "None")
MOMENT = 3_000  # What is polled is seen this late at most, in milliseconds.


def objective(case, repo):
    parts, words_of = OBJECTIVES[case], TASKS if case == "many" else PARTS
    where = "In the repository {}, add ".format(os.path.basename(repo))
    done = "is finished when a test is beside it, `sh check.sh <folder>` passes, and it is committed."
    if len(parts) == 1:
        return "{}`{}` with {}. It {}".format(where, parts[0], words_of[parts[0]], done)
    lines = ["{}. `{}` with {}.".format(n, part, words_of[part]) for n, part in enumerate(parts, 1)]
    words = "{}{} functions:\n{}\nEach {}".format(
        where, {3: "three", 6: "six"}[len(parts)], "\n".join(lines), done)
    return words + (" One agent only." if case == "one" else "")


def repository(j, name, case):
    """A repository of this run, whose checks take a known time."""
    path = j.scratch_repository(name)
    J.write_text(os.path.join(path, "README.md"), README.format(name=name))
    J.write_text(os.path.join(path, "check.sh"), CHECK)
    for part in OBJECTIVES[case]:
        folder = os.path.join(path, os.path.dirname(part))
        os.makedirs(folder)
        J.write_text(os.path.join(folder, ".seconds"),
                     "{}\n".format(LONG_SECONDS if part == LONG else CHECK_SECONDS))
    # A check longer than what Claude Code gives a command by itself stays in the foreground.
    os.makedirs(os.path.join(path, ".claude"))
    J.write_text(os.path.join(path, ".claude", "settings.json"), json.dumps(
        {"env": {"BASH_DEFAULT_TIMEOUT_MS": "600000", "BASH_MAX_TIMEOUT_MS": "600000"}}))
    for args in (["add", "-A"], ["commit", "-q", "-m", "chore: the folders and their checks"]):
        done = j.run(["git", "-C", path, *args])
        j.require("{}: git {}".format(name, args[0]), done.returncode == 0, done.stderr)
    return path


def overlap(turns):
    """The most of `turns` (lists of (start, end) of one agent) that ran at one moment."""
    edges = sorted((at, step) for spans in turns for start, end in spans
                   for at, step in ((start, 1), (end, -1)))
    most = now = 0
    for _, step in edges:  # An end comes before a start of the same millisecond.
        now += step
        most = max(most, now)
    return most


def spans(launched, events, now):
    """The turns of an agent: from its launch or a prompt, to the end that follows. One that
    did not end runs until `now`."""
    found, since = [], launched
    for at, event in events:
        if event == "UserPromptSubmit":
            since = at if since is None else since
        elif since is not None:  # Stop, StopFailure, SessionEnd.
            found.append((since, max(at, since)))
            since = None
    return found + ([(since, max(now, since))] if since is not None else [])


class Run:
    """One objective given to one agent, and what the daemon wrote down since."""

    def __init__(self, j, role, case, n, repo):
        self.j, self.role, self.case, self.repo = j, role, case, repo
        self.what = "{} {} {}".format(role, case, n)
        self.boss = "{}-{}-{}{}".format(j.prefix, role[:5], case, n)
        self.began = time.time() * 1000
        self.delivered, self.still, self.same = {}, None, None

    def rows(self, query, *values):
        path = "file:" + os.path.join(self.j.state_dir, "volee.db") + "?mode=ro"
        store = sqlite3.connect(path, uri=True, timeout=5)
        try:
            return store.execute(query, values).fetchall()
        finally:
            store.close()

    def launched(self):
        """What was launched since the person's words, the first one first: the daemon wrote each
        down before it started. One that Claude Code never started is not counted."""
        found = []
        for body, at in self.rows(
                "SELECT body, opened_at FROM launch_records ORDER BY opened_at, rowid"):
            record = json.loads(body)
            session = record.get("session_id") or record.get("short_id")
            if session and not record.get("no_session"):
                found.append(dict(record, at=at, session=session))
        return found

    def workers(self):
        return [r for r in self.launched() if r["kind"] == "worker"]

    def coordinators(self):
        return [r for r in self.launched() if r["kind"] == "mission" and r["name"] != self.boss]

    def turns(self, record):
        events = self.rows(
            "SELECT received_at, event FROM hook_events WHERE session_id LIKE ? AND event IN "
            "('UserPromptSubmit', 'Stop', 'StopFailure', 'SessionEnd') ORDER BY seq",
            record["session"][:8] + "%")
        return spans(record["at"], events, time.time() * 1000)

    def ended(self, record):
        """When the first turn of `record` ended, or None."""
        ends = self.rows(
            "SELECT MIN(received_at) FROM hook_events WHERE session_id LIKE ? AND event IN "
            "('Stop', 'StopFailure', 'SessionEnd')", record["session"][:8] + "%")
        return ends[0][0]

    def look(self):
        """What changes by itself: the sessions Claude Code may show to volee, and the parts that
        reached the branch of a mission, with the moment they were first seen there."""
        # The agents choose the names of what they launch: every session here is the run's.
        ids = [s["sessionId"] for s in self.j.claude_sessions(unfiltered=True) if s.get("sessionId")]
        if set(ids) - set(self.j.ids):
            self.j.ids.extend(sorted(set(ids) - set(self.j.ids)))
            self.j._write_allowed()
        git = ["git", "-C", self.repo]
        branches = self.j.run(git + ["for-each-ref", "--format=%(refname)", "refs/heads/mission/"])
        for branch in branches.stdout.split():
            files = self.j.run(git + ["ls-tree", "-r", "--name-only", branch]).stdout.splitlines()
            for part in set(OBJECTIVES[self.case]) & set(files):
                self.delivered.setdefault(part, time.time() * 1000)

    def writer(self, part):
        """(the worker that first wrote `part`, when), or None."""
        first = None
        # By its tools, or by a command that writes it, from any folder.
        writes = re.compile(r"(>|\btee( -a)?)\s*['\"]?(\S*/)?" + re.escape(os.path.basename(part)))
        for worker in self.workers():
            session = next((s for s in self.j.ids if s.startswith(worker["session"])), None)
            for entry in J.Agent(self.j, worker["name"], session, None).transcript() if session else []:
                content = (entry.get("message") or {}).get("content")
                for block in content if isinstance(content, list) else []:
                    if block.get("type") != "tool_use":
                        continue
                    given = block.get("input") or {}
                    command = str(given.get("command") or "")
                    if not (str(given.get("file_path") or "").endswith("/" + part)
                            and block.get("name") in ("Write", "Edit", "MultiEdit")
                            or writes.search(command)):
                        continue
                    at = moment(entry.get("timestamp"))
                    if at and (first is None or at < first[1]):
                        first = (worker, at)
        return first

    def started(self, part):
        """When the work on `part` started: the turn of its worker, or, in a turn that made what
        it needs first, the moment it is written. None while nobody wrote it."""
        found = self.writer(part)
        if not found:
            return None
        return found[1] if part == NEEDS and self.chained() else self.turn_of(*found)

    def turn_of(self, worker, wrote):
        """When the turn in which `worker` wrote something started."""
        return max([start for start, _ in self.turns(worker) if start <= wrote] or [worker["at"]])

    def chained(self):
        """Whether one worker made the short part and the one that needs it in one turn."""
        short, needs = self.writer(SHORT), self.writer(NEEDS)
        return bool(short and needs and short[0]["id"] == needs[0]["id"]
                    and self.turn_of(*needs) <= short[1])

    def over(self):
        """Whether what the run is judged on is known: everybody rests, or it can only be that."""
        self.look()
        workers = self.workers()
        now = time.time() * 1000
        quiet = workers and now - workers[-1]["at"] > 40_000
        # Every part is in somebody's hands: whoever was to be launched is.
        if self.case in ("cut", "many") and quiet and all(map(self.started, OBJECTIVES[self.case])):
            return True
        if (self.case == "needs" and SHORT in self.delivered and self.started(NEEDS)
                and self.started(LONG)):
            return True
        return self.rests()

    def rests(self):
        """Nobody works, no report is on its way, and nothing moved for 25 s."""
        agents = {a.get("session_id") or name: a for name, a in listed(self.j).items()}
        states = {r["session"]: next((state(a) for s, a in agents.items()
                                      if s.startswith(r["session"])), "None") for r in self.launched()}
        try:
            with open(os.path.join(self.j.state_dir, "child-reports.json"), encoding="utf-8") as file:
                reports = json.load(file).get("reports", [])
        except (OSError, ValueError):
            reports = []
        coming = [r for r in reports if r["state"] == "waiting" and r["what"] not in SILENT]
        ends = self.rows("SELECT COUNT(*) FROM hook_events WHERE event = 'Stop'")[0][0]
        asks = "needs-input" in states.values()
        seen = (states, len(reports), ends)
        if not (ends or asks) or coming or any(s not in RESTING for s in states.values()):
            self.still = None
        elif self.still is None or seen != self.same:
            self.still = time.monotonic()
        self.same = seen
        return self.still is not None and time.monotonic() - self.still > 25

    def tell(self):
        """What was seen, in seconds since the first launch, and the line of the table."""
        workers, say = self.workers(), self.j.say
        zero = workers[0]["at"] if workers else self.began
        after = lambda at: "-" if at is None else "{:.0f}".format((at - zero) / 1000)
        say("MEASURE {}: the first worker is launched {:.0f} s after the person's words".format(
            self.what, (zero - self.began) / 1000) if workers else
            "MEASURE {}: no worker".format(self.what))
        for worker in workers:
            say("MEASURE {}: {} launched at {} s, in {}, first turn ended at {} s, {}".format(
                self.what, worker["name"], after(worker["at"]), worker.get("mission"),
                after(self.ended(worker)), worker.get("model")))
        for part in OBJECTIVES[self.case]:
            say("MEASURE {}: {} started at {} s, on the branch of its mission at {} s".format(
                self.what, part, after(self.started(part)), after(self.delivered.get(part))))
        boss = [r for r in self.launched() if r["name"] == self.boss]
        session = next((s for s in self.j.ids if boss and s.startswith(boss[0]["session"])), "")
        agent = J.Agent(self.j, self.boss, session, None)
        models = sorted({(e.get("message") or {}).get("model") or "" for e in agent.transcript()
                         if e.get("type") == "assistant"})
        say("MEASURE {}: ran on {}; questions to the person: {}; coordinators under it: {}; refused "
            "by auto mode: {}".format(self.what, models, len(agent.tool_calls("AskUserQuestion")),
                                      len(self.coordinators()), self.refused() or "nothing"))
        for at, line in self.rows("SELECT at, message FROM journal ORDER BY id"):
            say("journal {:>5} s: {}".format(after(at), line[:160]))
        gaps = ["+{:.0f}".format((b["at"] - a["at"]) / 1000) for a, b in zip(workers, workers[1:])]
        return [self.what, len(workers), len(self.coordinators()),
                overlap([self.turns(w) for w in workers]), " ".join(gaps) or "-"]

    def refused(self):
        """What Claude Code's auto mode refused the agent that hands out the work: [why]."""
        boss = [r["session"] for r in self.launched() if r["name"] == self.boss]
        return [json.loads(payload).get("reason") or "?" for payload, in self.rows(
            "SELECT payload FROM hook_events WHERE event = 'PermissionDenied' AND session_id LIKE ?",
            boss[0][:8] + "%")] if boss else []

    def judge(self):
        """The checks of the case. Each says what was seen instead."""
        check, workers = self.j.check, self.workers()
        if not workers and self.refused():
            # It says nothing of how the work is shared, for or against: to be played again.
            check("{}: Claude Code lets it launch".format(self.what), False, self.refused())
            return
        seen = [(w["name"], w["at"]) for w in workers]
        most = overlap([self.turns(w) for w in workers])
        check("{}: never more than three workers at once".format(self.what), most <= 3, most)
        if self.case in ("simple", "one"):
            check("{}: exactly one worker".format(self.what), len(workers) == 1, seen)
            if self.role == "lead":
                check("{}: no coordinator".format(self.what), not self.coordinators(),
                      [c["name"] for c in self.coordinators()])
            return
        check("{}: several workers".format(self.what), len(workers) > 1, seen)
        if self.case == "needs":
            return self.judge_needs()
        end = self.ended(workers[0]) if workers else None
        check("{}: the second is launched before the first ended its turn".format(self.what),
              len(workers) > 1 and (end is None or workers[1]["at"] < end), (seen, end))

    def over_with(self, part):
        """When `part` was delivered and the turn that made it ended: a worker may commit before
        its checks. Never, when the run ended before that."""
        made = self.writer(part)
        if part not in self.delivered or not made:
            return float("inf")
        now = time.time() * 1000
        end = next((end for start, end in self.turns(made[0]) if start <= made[1] <= end), now)
        return max(self.delivered[part], end)

    def judge_needs(self):
        check, on = self.j.check, self.delivered
        starts = {part: self.started(part) for part in OBJECTIVES["needs"]}
        by = {part: (self.writer(part) or ({"name": None},))[0]["name"] for part in starts}
        seen = (starts, on, by)
        long_on = self.over_with(LONG)
        check("{}: the two that do not block each other overlap".format(self.what),
              starts[LONG] and starts[SHORT] and SHORT in on
              and by[LONG] != by[SHORT] and starts[SHORT] < long_on and starts[LONG] < on[SHORT], seen)
        chained = self.chained()
        if chained:
            self.j.say("MEASURE {}: chained: one worker has the short one and the third in one "
                       "task".format(self.what))
        check("{}: the third starts once the one it needs is delivered, or made by the same "
              "worker".format(self.what), chained or starts[NEEDS] and SHORT in on
              and starts[NEEDS] >= on[SHORT] - MOMENT, seen)
        check("{}: and does not wait for the long one".format(self.what),
              starts[NEEDS] and starts[NEEDS] < long_on, seen)


def moment(stamp):
    """`2026-12-28T01:02:03.456Z` in milliseconds since the Unix epoch, or None."""
    try:
        return datetime.fromisoformat(str(stamp).replace("Z", "+00:00")).timestamp() * 1000
    except ValueError:
        return None


def forget(j, n):
    """Nothing of a run is left for the next one: the daemon first, so that no report starts
    again who was just stopped, then every session, and what the daemon wrote is put aside."""
    j.require("the daemon of the run stops", j.stop_daemon())
    for session in j.claude_sessions(unfiltered=True):
        if session.get("id") and session.get("pid"):
            j.run([j.claude_program, "stop", session["id"]])
    j.require("no session of the run is left", j.wait(
        lambda: not [s for s in j.claude_sessions(unfiltered=True) if s.get("pid")], 60, 1))
    j.stop_daemon()  # The last hooks of a session may have started one.
    os.rename(j.state_dir, "{}-{}".format(j.state_dir, n))
    os.makedirs(j.state_dir, mode=0o700)


def one(j, role, case, n, repo):
    # A lead reads the list of the repositories: only this one is in it.
    listing = os.path.join(j.config_dir, "repos.json")
    if os.path.exists(listing):
        os.remove(listing)
    added = j.volee("repos", "add", repo)
    j.require("the repository is listed", added.returncode == 0, added.stderr)
    j.require("the daemon starts", j.start_daemon())
    run = Run(j, role, case, n, repo)
    words = objective(case, repo)
    if role == "lead":
        command = ["lead", run.boss, words, "--repo", repo] + BOSS_MODEL + WORKERS
    else:
        command = ["mission", run.boss, words, "--repo", repo] + WORKERS
    done = j.volee("launch", *command)
    j.require(run.what + ": it is launched", done.returncode == 0,
              (done.stdout[-400:], done.stderr[-400:]))
    if not j.wait(run.over, 900, 1):
        j.say("MEASURE {}: not over after 15 minutes, judged as it is".format(run.what))
    line, before = run.tell(), len(j.results)
    run.judge()
    failed = sum(not passed for _, passed in j.results[before:])
    chained = case == "needs" and run.chained()
    told = "as asked" + ", chained" * chained if not failed else "{} NOT as asked".format(failed)
    return line + [told if run.workers() or not run.refused() else "REFUSED, nothing launched",
                   "{:.0f}".format(time.time() - run.began / 1000)]


def run(j):
    plan = [(role, case, n) for role in os.environ.get("ROLES", ROLES).split(",")
            for case in os.environ.get("CASES", ",".join(CASES[role])).split(",")
            if case in CASES[role] for n in range(1, int(os.environ.get("REPEAT", "3")) + 1)]
    j.require("something is asked of the journey", plan)
    j.config("agents = { poll_interval = 2 },\n  reports = { wake = true },\n")
    repos = {key: repository(j, "shop-{}-{}{}".format(key[0][:5], key[1], key[2]), key[1])
             for key in plan}
    J.write_claude_json(j.claude_config, [j.workdir] + list(repos.values()))
    table = [["run", "workers", "coordinators", "at once", "between launches, s", "", "took, s"]]
    try:
        for at, key in enumerate(plan):
            j.say("######## {} {} {}".format(*key))
            try:
                table.append(one(j, *key, repos[key]))
            except J.Stop:
                table.append(["{} {} {}".format(*key)] + ["?"] * 4 + ["stopped there", "?"])
            if at + 1 < len(plan):
                forget(j, at)
    finally:
        for line in table:
            j.say("TABLE  {:<22} {:>7} {:>12} {:>7}   {:<20} {:<26} {}".format(*map(str, line)))


if __name__ == "__main__":
    J.main("parallel-by-default", run, description=__doc__)
