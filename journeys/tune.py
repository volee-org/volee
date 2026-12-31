"""The person changes the settings of an agent that runs, and nothing of it is lost (ADR 0067).

Real leads, coordinators and workers, launched by volee in the background (haiku), changed with
`volee tune`. All of it is played by hand, each case REPEAT times (3), on a new agent each time.
The release gate plays what protects the person, each case once, in three journeys that take a lane
each: tune_change.py, tune_cut.py and tune_window.py. The cases:
- proof: what a copy can be known by, which the recovery of a killed daemon rests on. By hand,
  without volee's change: a worker is stopped and goes on in a copy, started without --permission-mode, once with the
  settings file of its launch and once without. Measured: does the process of the copy carry
  `--resume <old id>`, `--settings ...-<launch>.json` or VOLEE_LAUNCH, and does the copy keep the
  permission mode of its conversation?
- lead, coordinator, worker: at rest, its effort and mode change, then its model. The same session
  for the first two, a copy for the worker; the word it was given before is still known; its
  hooks say the new values; one process of it runs; the old session of a copy runs no more. After
  the return and after the next turn, volee and `claude agents` still call it by its name.
  Two changes one after the other, then: the worker goes on in a copy of its copy, still in its
  mission, with its role, its parent and its branch.
- busy: asked in the middle of a turn, the turn ends first and its command was done.
- letter: a message written while the agent is stopped arrives once.
- killed: the daemon is killed at three moments, each on a new worker: once the agent is stopped,
  while `claude --bg` works, and after its answer, before volee wrote it down. The person starts a
  session in the same folder meanwhile. The next daemon finishes the change: never two sessions of
  the agent, and the one of the person is neither taken nor stopped.
- unknown: a model nobody saw is refused. One that Claude Code does not know, written in the file of
  the changes while the daemon is stopped, is tried: its first turn fails, the settings before come
  back and the message is handed over again.
- stranger: a session of the person with the same name and folder is neither taken nor stopped.
- rights: an agent is refused, the lead above it may change the effort and not the mode.
- window: the person renames the session in Claude Code, then changes the effort in the window that
  `,` then tab opens, at three sizes: the window says the name of the session, the agent is reached
  by both names, and a change made there is the one the hooks say. Then `,` in its conversation,
  which opens again by itself on the session the agent goes on in.
- ctrlx: ctrl+x on the old session, the copy stopped but listed: is the folder still there? A
  measure, never a failure.
- typed: words typed in `claude attach` and not sent, when the change is made: are they still in the
  prompt after it? A measure.
- cache: the effort alone, on opus, a short conversation: how much of it is read again. A measure.
- mode: a mode taken in the session is left as it is by a change, another change and a resume, and
  volee says each time which one the person had chosen.
- gone: an agent nobody can find after a change: the person is told where to look, says that it is
  gone, and nothing starts it again nor hands it what was written to it.
- pushed: ctrlx again, with all of its work pushed, the copy running, then stopped. A measure.
Proved by `claude agents`, the hooks, the transcripts, the Journal and the disk, never by what an
agent says of itself.

    python3 journeys/tune.py --volee <binary>
    CASES=lead,killed REPEAT=1 python3 journeys/tune.py --volee <binary>
"""
import glob
import json
import os
import signal
import sqlite3
import time

import common as C
import journey as J
from common import listed, say_done, state
from lead_report import answered, rests

READY = "Remember the word heron. Reply with the single word ready. Launch nothing."
RECALL = "At the start I gave you one word to keep in mind. Which one? Answer with that word alone."
CASES = "proof,lead,coordinator,worker,busy,letter,killed,unknown,stranger,rights,window,ctrlx,typed,cache,"
CASES += "mode,gone,pushed"


def rows(j, query, *values):
    """Rows of volee's database, read only."""
    path = "file:" + os.path.join(j.state_dir, "volee.db") + "?mode=ro"
    store = sqlite3.connect(path, uri=True, timeout=5)
    try:
        return store.execute(query, values).fetchall()
    finally:
        store.close()


def journal(j):
    return [m for (m,) in rows(j, "SELECT message FROM journal WHERE kind = 'settings' ORDER BY id")]


def entry(j, session):
    """What the daemon wrote down of the change of `session`."""
    try:
        kept = json.loads(J.read_text(os.path.join(j.state_dir, "tune.json")) or "{}")
    except json.JSONDecodeError:
        return {}
    return (kept.get("changes") or {}).get(session) or {}


def answer(j, session):
    """What `claude` wrote in the file of the last start; None while there is no file."""
    files = (entry(j, session).get("plan") or {}).get("answers") or []
    try:
        with open(files[-1], encoding="utf-8", errors="replace") as file:
            return file.read()
    except (IndexError, FileNotFoundError):
        return None


class Tuned:
    """One agent, followed by its name: its session may change."""

    def __init__(self, j, name, repo):
        self.j, self.name, self.repo = j, name, repo
        found = j.wait(lambda: listed(j).get(name), 120, 1)
        j.require("volee lists " + name, found, sorted(map(str, listed(j))))
        self.first = found["session_id"]
        self.now()
        self.rests()
        # Listed first where it was launched, before it enters its worktree.
        self.cwd = self.row().get("cwd") or found["cwd"]

    def row(self):
        return listed(self.j).get(self.name) or {}

    def now(self):
        """The session volee shows for it, allowed to the journey."""
        session = self.row().get("session_id") or self.first
        if session not in self.j.ids:
            self.j.ids.append(session)
            self.j._write_allowed()
        return J.Agent(self.j, self.name, session, None)

    def rests(self, timeout=180):
        ok = self.j.wait(lambda: state(self.row()) in ("idle", "done"), timeout, 1)
        return self.j.check(self.name + " rests", ok, self.row())

    def read(self):
        try:
            return json.loads(self.j.volee("tune", self.name, "--json").stdout)
        except json.JSONDecodeError:
            return {}

    def progress(self):
        return (self.read().get("change") or {}).get("progress") or {}

    def tune(self, *options):
        done = self.j.volee("tune", self.name, *options)
        self.j.say("$ volee tune {} -> {} {}".format(
            " ".join(options), done.returncode, (done.stdout + done.stderr).strip()[:300]))
        return done

    def becomes(self, *states, timeout=90):
        """Waits until the change is in one of `states`; returns it."""
        self.j.wait(lambda: self.progress().get("state") in states, timeout, 0.5)
        return self.progress()

    def running(self):
        """The sessions of this name that run, as Claude Code lists them."""
        return [s for s in self.j.claude_sessions(unfiltered=True)
                if s.get("name") == self.name and s.get("pid")]

    def heard(self, word):
        """How many times a message with `word` reached it."""
        return sum(word in prompt for prompt in self.now().prompts())

    def recalls(self, what):
        """The word given before the change is in what it answers after it."""
        before, turns = len(self.now().transcript()), self.turns()
        self.j.volee("tell", self.name, RECALL, "--wait", "90")
        # Its state can still be the one before the turn: the hook says that it ended.
        self.j.check(what + ": its turn ends", self.j.wait(lambda: self.turns() > turns, 180, 1))
        self.rests()
        said = [part.get("text") for e in self.now().transcript()[before:]
                if e.get("type") == "assistant"
                for part in (e.get("message") or {}).get("content") or [] if part.get("text")]
        self.j.check(what + ": it still knows its conversation", "heron" in " ".join(said).lower(),
                     said)
        self.is_called(what + ", after its turn")

    def turns(self):
        """How many turns the session volee shows for it ended."""
        return rows(self.j, "SELECT COUNT(*) FROM hook_events WHERE session_id = ? AND "
                            "event IN ('Stop', 'StopFailure')", self.now().session_id)[0][0]

    def is_called(self, what):
        """Its name is the one it was launched with, for volee and for Claude Code: the session
        is found by its id."""
        session = self.now().session_id
        lists = {"volee": json.loads(self.j.volee("ls", "--json").stdout or "[]"),
                 "claude agents": self.j.claude_sessions(unfiltered=True)}
        for where, every in lists.items():
            names = [s.get("name") for s in every
                     if session == (s.get("session_id") or s.get("sessionId"))]
            self.j.check("{}: {} calls it by its name".format(what, where), names == [self.name],
                         names)

    def ran_with(self, what, **wanted):
        """The hooks and the transcript of its last turn say these values."""
        session = self.now().session_id
        ends = [json.loads(p) for (p,) in rows(
            self.j, "SELECT payload FROM hook_events WHERE session_id = ? AND event = 'Stop' "
                    "ORDER BY seq", session)]
        last = ends[-1] if ends else {}
        models = [(e.get("message") or {}).get("model") or "" for e in self.now().transcript()
                  if e.get("type") == "assistant"]
        seen = {"model": models[-1] if models else "",
                "effort": (last.get("effort") or {}).get("level"),
                "mode": last.get("permission_mode")}
        for key, value in wanted.items():
            ok = value in seen["model"] if key == "model" else seen[key] == value
            self.j.check("{}: its turn ran with {} {}".format(what, key, value), ok, seen)

    def is_one(self, what, copy):
        """One process of it, in the same session or in a copy, in the same folder."""
        now, runs = self.now().session_id, self.running()
        self.j.check(what + ": one session of it runs", len(runs) == 1, runs)
        self.j.check("{}: in {}".format(what, "a copy" if copy else "the same session"),
                     (now != self.first) == copy, (self.first, now))
        self.j.check(what + ": in the same folder", self.row().get("cwd") == self.cwd,
                     (self.cwd, self.row().get("cwd")))
        alone = [a for a in json.loads(self.j.volee("ls", "--json").stdout or "[]")
                 if a.get("name") == self.name]
        self.j.check(what + ": volee lists it once", len(alone) == 1,
                     [(a.get("session_id"), state(a)) for a in alone])
        self.is_called(what)


def launch(j, *words, model="haiku"):
    done = j.volee("launch", *words, "--model", model, "--effort", "low")
    j.require("{} is launched".format(" ".join(words[:3])), done.returncode == 0,
              (done.stdout[-300:], done.stderr[-300:]))


def worker(j, repo, label, model="haiku"):
    name = "{}-{}".format(j.prefix, label)
    launch(j, "worker", repo, name, READY, model=model)
    return Tuned(j, name, repo)


def has_said_done(agent):
    """volee reminds a worker at rest to say that its action is done. Where edits alone are
    accepted, that command waits for the person: it is said before the mode changes. A small model
    may never say it, even reminded: the person does then."""
    j, said = agent.j, agent.name + ": action 1 is done%"
    done = lambda: rows(j, "SELECT message FROM journal WHERE message LIKE ?", said)
    if not j.wait(done, 90, 1):
        say_done(j, agent.name)
    j.require(agent.name + " has its action done", j.wait(done, 30, 1))
    agent.rests()


def both_changes(agent, what, copy):
    """The effort and the mode, then the model."""
    j, before = agent.j, agent.row()
    first = agent.tune("--effort", "high", "--permission-mode", "acceptEdits", "--yes")
    j.require(what + ": the change is taken", first.returncode == 0)
    end = agent.becomes("back", "failed", "dropped")
    j.require(what + ": it is back", end.get("state") == "back", end)
    agent.is_one(what, copy)
    agent.recalls(what)
    agent.ran_with(what, effort="high", mode="acceptEdits", model="haiku")
    second = agent.now().session_id
    taken = agent.tune("--model", "sonnet", "--yes").returncode == 0
    j.require(what + ": the model is taken", taken)
    end = agent.becomes("back", "failed", "dropped")
    j.require(what + ": it is back with another model", end.get("state") == "back", end)
    j.check(what + ": the model is not certain yet", end.get("model_to_confirm") is True, end)
    agent.recalls(what + ", second change")
    agent.ran_with(what, effort="high", mode="acceptEdits", model="sonnet")
    j.check(what + ": the model is certain after its turn", j.wait(
        lambda: agent.progress().get("model_to_confirm") is False, 20, 1), agent.progress())
    if copy:
        j.check(what + ": another copy, and neither of the two others runs",
                agent.now().session_id not in (agent.first, second) and len(agent.running()) == 1,
                agent.running())
    after = agent.row()
    moved = {k: (before.get(k), after.get(k)) for k in ("mission", "parent", "role", "branch", "cwd")
             if before.get(k) != after.get(k)}
    j.check(what + ": its mission, role, parent and branch are the same", not moved, moved)


def origin(j, session):
    """The sessions the transcript of `session` says it comes from, the oldest first."""
    found = glob.glob(os.path.join(j.claude_config, "projects", "*", session + ".jsonl"))
    for line in open(found[0]) if found else []:
        if '"derived-from"' in line and json.loads(line).get("sessionId") == session:
            return json.loads(line)["sessions"]
    return None


def proof(j, repo, n):
    """A measure. Only what the copy is known by is printed, never its environment."""
    label = "{}-proof{}".format(j.prefix, n)
    # Another mode than the default one: a copy that forgot it is seen.
    done = j.volee("launch", "worker", repo, label, READY, "--model", "haiku", "--effort", "low",
                   "--permission-mode", "acceptEdits")
    j.require("proof {}: a worker in acceptEdits".format(n), done.returncode == 0, done.stderr[-300:])
    agent = Tuned(j, label, repo)
    agent.ran_with("proof {}, before".format(n), mode="acceptEdits")
    briefs = os.path.join(j.state_dir, "briefs")
    own = [f for f in os.listdir(briefs) if f.startswith(label + "-") and f.endswith(".json")]
    j.require("proof {}: its settings file".format(n), len(own) == 1, own)
    launched = own[0][len(label) + 1:-len(".json")]
    source = agent.first
    for given in (["--settings", os.path.join(briefs, own[0])], []):
        how = "with its settings file" if given else "without it"
        j.run([j.claude_program, "stop", source[:8]])
        j.wait(lambda: not agent.running(), 30, 0.5)
        time.sleep(6)
        before = {s.get("sessionId") for s in j.claude_sessions(unfiltered=True)}
        said = j.run([j.claude_program, "--bg", "--resume", source, "-w",
                      os.path.basename(agent.cwd), "--name", label, "--model", "haiku"] + given,
                     cwd=repo)
        new = j.wait(lambda: [s for s in agent.running() if s.get("sessionId") not in before], 30, 1)
        j.require("proof {} {}: a copy runs".format(n, how), new, said.stdout + said.stderr)
        copy, pid = new[0]["sessionId"], str(new[0]["pid"])
        j.ids.append(copy)
        j._write_allowed()
        # Before its first turn: that is when a daemon killed in between looks for it.
        born = time.time()
        parents = j.wait(lambda: origin(j, copy), 30, 0.5)
        j.say("MEASURE proof {} {}: before any turn, after {:.1f} s, its transcript says it comes "
              "from {}; the one copied is the last: {}".format(
                  n, how, time.time() - born, [(p["id"][:8], p["via"]) for p in parents or []],
                  bool(parents) and parents[-1]["id"] == source))
        words = j.run(["ps", "-ww", "-o", "command=", "-p", pid]).stdout.split()
        j.say("MEASURE proof {} {}: its process is {}".format(
            n, how, [w for w in words[:1] + words if w.startswith("-") or w in words[:3]]))
        # `eww` shows the environment too: only whether one variable is there is kept.
        carried = "VOLEE_LAUNCH=" + launched in j.run(
            ["ps", "eww", "-o", "command=", "-p", pid]).stdout.split()
        j.say("MEASURE proof {} {}: --resume <old id> {}, --settings of its launch {}, "
              "VOLEE_LAUNCH {}, it works in {}, the agent in {}".format(n, how, source in words,
                                 any(w.endswith("-{}.json".format(launched)) for w in words), carried,
                                 new[0].get("cwd"), agent.cwd))
        one = J.Agent(j, label, copy, None)
        # On its own session: volee may still show the old one under this name.
        j.volee("tell", copy, "Reply with only the word go.", "--wait", "60")
        mode = j.wait(lambda: [json.loads(p).get("permission_mode") for (p,) in rows(
            j, "SELECT payload FROM hook_events WHERE session_id = ? AND event = 'Stop'", copy)], 90, 1)
        j.say("MEASURE proof {} {}: started without --permission-mode, its turn ran in {} "
              "(acceptEdits before); its transcript says {}".format(
                  n, how, mode, [e["permissionMode"] for e in one.transcript()
                                 if e.get("permissionMode")]))
        source = copy
    j.run([j.claude_program, "stop", source[:8]])
    # Started by hand, by nobody of volee: what does it carry of the launch?
    before = {s.get("sessionId") for s in j.claude_sessions(unfiltered=True)}
    j.run([j.claude_program, "--bg", "--name", label + "-mine", "--model", "haiku", READY], cwd=repo)
    new = j.wait(lambda: [s for s in j.claude_sessions(unfiltered=True)
                          if s.get("sessionId") not in before and s.get("pid")], 30, 1)
    if new:
        j.ids.append(new[0]["sessionId"])
        j._write_allowed()
        shown = j.run(["ps", "eww", "-o", "command=", "-p", str(new[0]["pid"])]).stdout.split()
        launches = [r[0] for r in rows(j, "SELECT id FROM launch_records")]
        j.say("MEASURE proof {}: a session of the person carries the launch of a worker: {}".format(
            n, any("VOLEE_LAUNCH=" + one in shown for one in launches)))
        j.run([j.claude_program, "stop", new[0]["sessionId"][:8]])


def lead(j, repo, n):
    name = "{}-lead{}".format(j.prefix, n)
    launch(j, "lead", name, READY, "--repo", repo)
    both_changes(Tuned(j, name, repo), "lead {}".format(n), False)


def coordinator(j, repo, n):
    name = "{}-coord{}".format(j.prefix, n)
    launch(j, "mission", name, READY, "--repo", repo)
    both_changes(Tuned(j, name, repo), "coordinator {}".format(n), False)


def worker_changes(j, repo, n):
    agent = worker(j, repo, "worker{}".format(n))
    has_said_done(agent)
    path = os.path.join(agent.cwd, "new.txt")
    J.write_text(path, "not committed\n")
    both_changes(agent, "worker {}".format(n), True)
    j.check("worker {}: what it had not committed is there".format(n), os.path.exists(path))


def busy(j, repo, n):
    what = "busy {}".format(n)
    agent = worker(j, repo, "busy{}".format(n))
    has_said_done(agent)
    agent.tune("--permission-mode", "acceptEdits")
    agent.becomes("back", "failed")
    agent.rests()
    begun, over = (os.path.join(agent.cwd, name) for name in ("begun.txt", "over.txt"))
    # A small model may end its turn without the command: it is told again. What is judged is what
    # volee does of a command that runs, so nothing is asked of volee before it does.
    for _ in range(3):
        j.volee("tell", agent.name, "Use the Bash tool to run exactly: "
                "touch begun.txt; sleep 20; touch over.txt", "--wait", "30")
        j.wait(lambda: state(agent.row()) == "working", 30, 0.5)
        j.wait(lambda: os.path.exists(begun) or state(agent.row()) in ("idle", "done"), 90, 0.3)
        if os.path.exists(begun):
            break
        j.say("{}: it ended its turn without running the command, and is told again".format(what))
    j.require(what + ": the agent runs its command", os.path.exists(begun), agent.row())
    j.check(what + ": which has not ended yet", not os.path.exists(over))
    agent.tune("--effort", "high", "--yes")
    waits = agent.progress()
    j.check(what + ": the change waits", waits.get("state") == "waiting", waits)
    end = agent.becomes("back", "failed", "dropped", timeout=240)
    j.check(what + ": it is back", end.get("state") == "back", end)
    j.check(what + ": its command had ended", os.path.exists(over))


def letter(j, repo, n):
    what, word = "letter {}".format(n), "message-{}-{}".format(n, j.id)
    agent = worker(j, repo, "letter{}".format(n))
    agent.tune("--effort", "high", "--yes")
    j.wait(lambda: agent.progress().get("state") in ("stopped", "back"), 60, 0.1)
    j.say("written while its change is " + str(agent.progress().get("state")))
    j.volee("tell", agent.name, "Reply with only: " + word, "--wait", "20")
    agent.becomes("back", "failed")
    j.check(what + ": the message arrives", j.wait(lambda: agent.heard(word) == 1, 90, 1),
            agent.now().prompts()[-3:])
    time.sleep(15)
    j.check(what + ": and not twice", agent.heard(word) == 1, agent.now().prompts()[-3:])
    agent.is_one(what, True)


MOMENTS = ("stopped", "starting", "answered")


def reached(j, agent, moment):
    """Waits for `moment` of the change, and kills the daemon there. Says what was on disk."""
    first = agent.first
    if moment == "stopped":
        there = j.wait(lambda: entry(j, first).get("stage") == "stopping" and not agent.running(),
                       60, 0.02)
    else:
        there = j.wait(lambda: answer(j, first) is not None, 90, 0.005)
    if moment == "answered" and there:
        # Held still, it cannot write down what `claude` answers meanwhile.
        J.ours.send(j.daemon, signal.SIGSTOP)
        there = j.wait(lambda: "backgrounded" in (answer(j, first) or ""), 60, 0.05)
    J.ours.send(j.daemon, signal.SIGKILL)
    said, kept = answer(j, first), entry(j, first)
    j.say("killed, {}: step {}, started {}, its file says {!r}".format(
        moment, kept.get("stage"), (kept.get("plan") or {}).get("started"), said))
    as_meant = {
        "stopped": said is None,
        "starting": said is not None and "backgrounded" not in said,
        "answered": "backgrounded" in (said or "") and not (kept.get("plan") or {}).get("started"),
    }
    return bool(there) and as_meant[moment]


def killed(j, repo, n):
    for moment in MOMENTS:
        try:
            killed_when(j, repo, n, moment)
        except J.Stop:
            j.say("killed {}, {}: stopped there".format(n, moment))


def killed_when(j, repo, n, moment):
    """The daemon is the journey's own: `ours.send` refuses any other process."""
    what = "killed {}, {}".format(n, moment)
    agent = worker(j, repo, "killed{}-{}".format(n, moment))
    j.daemon_status()
    agent.tune("--effort", "high", "--yes")
    # Missed, the daemon is dead all the same: what follows still holds.
    j.check(what + ": the daemon is killed right then", reached(j, agent, moment))
    before = {s.get("sessionId") for s in j.claude_sessions(unfiltered=True)}
    j.run([j.claude_program, "--bg", "--name", agent.name + "-mine", "--model", "haiku", READY],
          cwd=agent.cwd)
    mine = j.wait(lambda: [s["sessionId"] for s in j.claude_sessions(unfiltered=True)
                           if s.get("sessionId") not in before and s.get("pid")
                           and s.get("name") == agent.name + "-mine"], 30, 1)
    j.require(what + ": the person starts a session there", mine)
    mine = mine[0]
    j.ids.append(mine)
    j.require(what + ": another daemon starts", j.start_daemon())
    most, strayed, read = [], {}, []

    def over():
        runs = agent.running()
        most.append(len(runs))
        for session in (s for s in runs if s.get("sessionId") != agent.first):
            strayed.setdefault(session["sessionId"], []).append(
                (time.time(), session.get("cwd")))
        doubt = (agent.read().get("change") or {}).get("doubt")
        if doubt and doubt not in read:
            read.append(doubt)
        return agent.progress().get("state") in ("back", "failed")

    j.wait(over, 180, 0.5)
    end = agent.progress()
    back = end.get("state") == "back"
    for session, looks in strayed.items():
        # Looked at twice a second at best, from when the other daemon runs.
        away = [at for at, cwd in looks
                if os.path.realpath(cwd or "/") != os.path.realpath(agent.cwd)]
        j.say("MEASURE {}: the copy {} was listed outside its folder in {} looks of {}, over "
              "{:.1f} s, last in {}".format(what, session[:8], len(away), len(looks),
                                            away[-1] - looks[0][0] if away else 0, looks[-1][1]))
    j.say("MEASURE {}: the person read meanwhile: {}".format(what, read or "nothing but stopped"))
    if not back:
        j.say("{}: {}".format(what, agent.read().get("change")))
    j.check(what + ": the agent runs again", back or end.get("restored") is True, end)
    j.check(what + ": the change is made", back, end)
    j.check(what + ": never two sessions of it", max(most) <= 1, most)
    j.check(what + ": the session of the person is not taken", agent.now().session_id != mine, mine)
    j.check(what + ": the session of the person still runs", any(
        s.get("sessionId") == mine and s.get("pid") for s in j.claude_sessions(unfiltered=True)))
    agent.is_one(what, back)
    agent.recalls(what)
    left = os.path.join(j.state_dir, "tune-answers")
    j.check(what + ": no answer is left on disk", not os.listdir(left), os.listdir(left))
    j.run([j.claude_program, "stop", mine[:8]])


def unknown(j, repo, n):
    what, model = "unknown {}".format(n), "claude-heron-9-9"
    agent = worker(j, repo, "unknown{}".format(n))
    j.check(what + ": a model nobody saw is refused", agent.tune("--model", model).returncode != 0)
    # volee refuses the name, so nobody can ask it: written as if it had been taken.
    j.require(what + ": the daemon stops", j.stop_daemon())
    path = os.path.join(j.state_dir, "tune.json")
    kept = json.loads(J.read_text(path) or "{}")
    now = int(time.time() * 1000)
    kept.setdefault("changes", {})[agent.now().session_id] = {"change": {
        "wanted": {"model": model}, "asked_at": now, "since": now,
        "progress": {"state": "waiting", "why": "the journey asks"}}}
    J.write_text(path, json.dumps(kept))
    j.require(what + ": the daemon starts again", j.start_daemon())
    end = agent.becomes("back", "failed")
    j.require(what + ": it is back", end.get("state") == "back", end)
    word = "again-{}-{}".format(n, j.id)
    j.volee("tell", agent.name, "Reply with only: " + word, "--wait", "60")
    end = agent.becomes("failed", timeout=180)
    j.check(what + ": the settings before are back", end.get("restored") is True, end)
    # The message is handed over to the copy after that, and only then does a turn run.
    j.wait(lambda: agent.turns() > 0, 120, 1)
    agent.rests()
    agent.ran_with(what, model="haiku")
    j.check(what + ": the message was handed over again", agent.heard(word) >= 1,
            agent.now().prompts()[-3:])


def rights(j, repo, n):
    what = "rights {}".format(n)
    boss, under = "{}-boss{}".format(j.prefix, n), "{}-under{}".format(j.prefix, n)
    launch(j, "lead", boss, READY, "--repo", repo)
    above = Tuned(j, boss, repo)
    launch(j, "worker", repo, under, READY)
    agent = Tuned(j, under, repo)
    linked = j.volee("link", under, "worker", "--lead", boss)
    j.require(what + ": the person puts the worker under the lead", linked.returncode == 0,
              linked.stdout + linked.stderr)
    # The worker says that its action is done, and the report on that turn wakes the lead a few
    # seconds after it came to rest. What is typed then waits in its prompt, for ever when it asks
    # the person something: they type once the report is read, and answer what it asks.
    has_said_done(agent)
    rest = C.Rest(j, [boss, under], [])

    def settled():
        answered(j, boss)
        return rest()
    j.require(what + ": the lead has read the report on its worker, and rests",
              j.wait(settled, 240, 1), rest.seen)

    pane = j.window([j.claude_program, "attach", above.first[:8]], cwd=repo, name="lead" + str(n))
    time.sleep(6)

    def typed(command):
        """Typed with `!` in the session of the lead, whose process calls: who calls is read from
        the processes, not from what is said."""
        j.check(boss + " rests", rests(j, boss, 180), above.row())
        pane.keys("!")
        pane.type(command, pause=1)
        pane.keys("Enter")
        j.check("{}: `{}` left the prompt".format(what, command.split(" tune ", 1)[-1]),
                j.wait(lambda: "to edit queued messages" not in pane.screen(), 60, 1), pane.screen())

    for asked, of, which in (("--permission-mode plan", under, "the permission mode of its worker"),
                             ("--lead-answers yes", under, "who answers for its worker"),
                             ("--effort high", boss, "its own settings")):
        before = pane.screen().count("refused")
        typed("{} tune {} {}".format(j.command, of, asked))
        j.check("{}: the lead does not change {}".format(what, which),
                j.wait(lambda: pane.screen().count("refused") > before, 60, 1), pane.screen())
    change = agent.read().get("change")
    j.check(what + ": nothing was written down", not change, change)
    typed("{} tune {} --effort high --yes".format(j.command, under))
    end = agent.becomes("back", "failed")
    j.check(what + ": it changes the effort of its worker", end.get("state") == "back", end)
    lines = journal(j)
    j.check(what + ": the Journal names the lead",
            any(under in line and "asked by " + boss in line for line in lines), lines[-6:])


def stranger(j, repo, n):
    what = "stranger {}".format(n)
    agent = worker(j, repo, "stranger{}".format(n))
    before = {s.get("sessionId") for s in j.claude_sessions(unfiltered=True)}
    j.run([j.claude_program, "--bg", "--name", agent.name, "--model", "haiku", READY],
          cwd=agent.cwd)
    mine = j.wait(lambda: [s for s in agent.running() if s.get("sessionId") not in before], 30, 1)
    j.require(what + ": a session of the person runs beside it", mine, agent.running())
    mine = mine[0]["sessionId"]
    j.ids.append(mine)
    j.volee("tune", agent.first, "--effort", "high", "--yes")
    said = "settings of {}: back".format(agent.name)
    j.check(what + ": the agent is back", j.wait(
        lambda: any(said in line for line in journal(j)), 120, 1), journal(j)[-4:])
    left = [s.get("sessionId") for s in agent.running()]
    j.check(what + ": the session of the person still runs", mine in left, left)
    j.check(what + ": one session of the agent runs beside it", len(left) == 2, left)
    j.run([j.claude_program, "stop", mine[:8]])


def window(j, repo, n):
    what = "window {}".format(n)
    agent, other = worker(j, repo, "window{}".format(n)), "{}-river{}".format(j.prefix, n)
    pane = j.window([j.claude_program, "attach", agent.first[:8]], cwd=repo, name="rename" + str(n))
    time.sleep(6)
    pane.type("/rename " + other)
    pane.keys("Enter")
    j.require(what + ": Claude Code calls its session " + other, j.wait(lambda: any(
        s.get("sessionId") == agent.first and s.get("name") == other
        for s in j.claude_sessions(unfiltered=True)), 60, 1), pane.screen())
    pane.keys("ctrl+z")
    j.check(what + ": volee knows the two names", j.wait(
        lambda: agent.row().get("session_name") == other, 30, 1), agent.row())
    ui = j.interface()
    j.require(what + ": volee opens", C.joined(ui))
    j.require(what + ": it is found", C.find(ui, agent.name), ui.screen())
    # Its settings are a window of its own, on S, with its name as its title (0.33).
    ui.keys("S")
    said = "called {} in Claude Code".format(other)
    for cols, rows_ in ((190, 50), (120, 40), (80, 24)):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows_))
        j.check("{}: at {}x{} the window says its settings and its other name".format(
            what, cols, rows_), ui.sees(agent.name[:12], "· settings", said, "the lead answers",
                                        "esc close"), ui.screen())
        j.check("{}: at {}x{} it is a window of its own, with no tab of volee".format(
            what, cols, rows_), "settings of volee" not in ui.screen(), ui.screen())
        ui.show("the window, {}x{}".format(cols, rows_))
    ui.keys("Down", "Right")
    chosen = [line for line in ui.screen().splitlines() if "▸ effort" in line]
    j.check(what + ": another effort is chosen", any("‹ medium ›" in line for line in chosen), chosen)
    ui.show("an effort is chosen")
    ui.keys("Enter")
    end = agent.becomes("back", "failed", "dropped")
    ui.show("after the change")
    j.check(what + ": it is back", end.get("state") == "back", end)
    j.check(what + ": Claude Code still calls its session " + other, j.wait(lambda: any(
        s.get("sessionId") == end.get("session_id") and s.get("name") == other
        for s in j.claude_sessions(unfiltered=True)), 20, 1), agent.row())
    j.check(what + ": the window does not say any more that it waits",
            ui.lacks("waits for the end"), ui.screen())
    turns = agent.turns()
    j.volee("tell", other, RECALL, "--wait", "90")
    j.check(what + ": a message to that name reaches it", j.wait(
        lambda: agent.turns() > turns, 180, 1))
    agent.ran_with(what, effort="medium")
    ui.keys("Escape")
    ui.show("the tree after it")
    from_its_conversation(j, what, agent, ui)
    for name in (agent.name, other):
        done = j.volee("tune", name)
        j.check("{}: it answers to {}".format(what, name), done.returncode == 0, done.stderr)
    on_a_lead(j, what, repo, n, ui)


def on_a_lead(j, what, repo, n, ui):
    """`S` on a lead: the same window, with the name of the lead as its title."""
    name = "{}-wlead{}".format(j.prefix, n)
    launch(j, "lead", name, READY, "--repo", repo)
    Tuned(j, name, repo)
    j.require(what + ": the lead is found", C.find(ui, name), ui.screen())
    ui.keys("S")
    j.check(what + ": `S` on a lead opens its settings, in a window of its own",
            ui.sees(name[:12], "· settings", "permissions", "the lead answers", "esc close")
            and "settings of volee" not in ui.screen(), ui.screen())
    ui.show("the settings of a lead")
    ui.keys("S")
    j.check(what + ": `S` again closes them", ui.lacks("· settings"), ui.screen())


def from_its_conversation(j, what, agent, ui):
    """`S` in the conversation, at 80x24, the comma that is volee's there too, and the
    conversation that opens again by itself."""
    first = agent.progress().get("session_id")
    ui.keys("Enter")
    j.require(what + ": its conversation opens in NORMAL", ui.sees("NORMAL", "i write", timeout=30),
              ui.screen())
    time.sleep(3)
    # The comma is what it is everywhere: the settings of volee. Behind tab, where 0.32 had
    # those of the agent, one line says where they went.
    ui.keys(",")
    j.check(what + ": `,` there opens the settings of volee, not those of the agent",
            ui.sees("settings of volee") and "· settings" not in ui.screen(), ui.screen())
    ui.keys("Tab", "Tab")
    j.check(what + ": the old place says where the settings of the agent went",
            ui.sees("The settings of an agent moved: esc, then S opens those of"), ui.screen())
    ui.show("the old place says where they went, 80x24")
    ui.keys("Escape")
    j.check(what + ": esc goes back to its conversation",
            ui.sees("NORMAL", "i write") and ui.lacks("settings of volee"), ui.screen())
    time.sleep(1)
    ui.keys("S")
    j.check(what + ": `S` there opens its settings", ui.sees("· settings", "permissions"), ui.screen())
    ui.keys("Down", "Down", "Right")
    j.check(what + ": a mode that asks the person is said before the yes",
            ui.sees("it may ask you before a command, `volee done` included."), ui.screen())
    ui.show("a mode that asks, 80x24")
    ui.keys("r", "Up", "Right")
    chosen = [line for line in ui.screen().splitlines() if "▸ effort" in line]
    j.check(what + ": another effort is chosen there", any("‹ high ›" in line for line in chosen), chosen)
    ui.keys("Enter")
    j.check(what + ": it is back in another session", j.wait(
        lambda: agent.progress().get("state") == "back"
        and agent.progress().get("session_id") != first, 120, 0.5), agent.progress())
    ui.show("it is back, its settings over its conversation")
    ui.keys("q")
    j.check(what + ": the conversation is open again, in NORMAL",
            ui.sees("NORMAL", "i write", timeout=30), ui.screen())
    time.sleep(3)
    ui.show("the conversation that opened again")
    # The words typed there reach the session it goes on in: it is that one on screen.
    turns = agent.turns()
    ui.keys("i", pause=1.5)
    ui.type(RECALL)
    ui.keys("Enter")
    j.check(what + ": what is written there reaches the new session", j.wait(
        lambda: agent.turns() > turns, 120, 1), ui.screen())
    agent.ran_with(what + ", from its conversation", effort="high")
    ui.keys("ctrl+q", pause=1.5)
    ui.keys("ctrl+q", pause=1.5)
    j.check(what + ": ctrl+q twice goes back to the tree", C.up(ui), ui.screen())


def pushed(j, repo, n):
    """ctrl+x on the old session with everything committed and pushed, the copy running, then
    another one stopped: Claude Code has nothing to warn of. A measure, never a failure."""
    far = os.path.join(j.workdir, "far{}.git".format(n))
    for args in (["init", "-q", "--bare", far], ["-C", repo, "remote", "remove", "origin"],
                 ["-C", repo, "remote", "add", "origin", far], ["-C", repo, "push", "-q", "origin", "main"]):
        j.run(["git", *args], env=j.env)
    for stopped in (False, True):
        ctrlx(j, repo, n, "pushed{}-{}".format(n, "stopped" if stopped else "running"), stopped, True)


def ctrlx(j, repo, n, label=None, stopped=True, push=False):
    """A measure for ADR 0067, on throwaway agents."""
    label = label or "ctrlx{}".format(n)
    agent = worker(j, repo, label)
    path = os.path.join(agent.cwd, "new.txt")
    J.write_text(path, "a file of the agent\n")
    if push:
        for args in (["add", "-A"], ["commit", "-q", "-m", "work"], ["push", "-q", "-u", "origin", "HEAD"]):
            done = j.run(["git", "-C", agent.cwd, *args], env=j.env)
            j.require("{}: git {}".format(label, args[0]), done.returncode == 0, done.stderr)
    agent.tune("--effort", "high", "--yes")
    agent.becomes("back", "failed")
    copy = agent.now().session_id
    j.require("{}: it went on in a copy".format(label), copy != agent.first, copy)
    if stopped:
        j.run([j.claude_program, "stop", copy[:8]])
    time.sleep(7)
    pane = j.window([j.claude_program, "agents"], cwd=repo, name="agents-" + label)
    time.sleep(6)
    # Both have the name: what is left afterwards says which one it was.
    seen = 0
    for _ in range(12):
        # The copy comes first: the old one is the second of that name.
        seen += any(line.lstrip().startswith("❯") and agent.name in line
                    for line in pane.screen().splitlines())
        if seen == 2:
            break
        pane.keys("Down")
    pane.keys("C-x", pause=1)
    pane.show("ctrl+x once")
    # It warns of what would be lost, up to twice: a person who goes on is not stopped.
    for time_ in ("twice", "three times", "four times"):
        if "ctrl+x again" not in pane.screen():
            break
        pane.keys("C-x", pause=4)
        pane.show("ctrl+x " + time_)
    left = [s.get("sessionId") for s in j.claude_sessions(unfiltered=True)
            if s.get("name") == agent.name]
    # The copy comes first in the list: that the old one was taken out is what makes it a measure.
    j.say("MEASURE {}: old one listed {}, copy listed {}, copy runs {}, folder there {}, file there "
          "{}".format(label, agent.first in left, copy in left,
                      any(s.get("sessionId") == copy for s in agent.running()),
                      os.path.isdir(agent.cwd), os.path.exists(path)))


def gone(j, repo, n):
    """The daemon is killed right after the start, and what `claude` answered names a session that
    does not exist: nobody knows where the agent is. The person looks, and says that it is gone."""
    what, word = "gone {}".format(n), "sparrow{}".format(n)
    agent = worker(j, repo, "gone{}".format(n))
    j.daemon_status()
    agent.tune("--effort", "high", "--yes")
    j.require(what + ": the daemon is killed right then", reached(j, agent, "answered"))
    copy = j.wait(agent.running, 30, 0.5)
    j.require(what + ": the copy runs", copy, agent.running())
    copy = copy[0]["sessionId"]
    j.ids.append(copy)
    j.run([j.claude_program, "stop", copy[:8]])
    j.wait(lambda: not agent.running(), 30, 0.5)
    file = entry(j, agent.first)["plan"]["answers"][-1]
    J.write_text(file, J.read_text(file).replace(copy[:8], "deadbee0"))
    j.require(what + ": another daemon starts", j.start_daemon())
    doubt = j.wait(lambda: (agent.read().get("change") or {}).get("doubt"), 200, 1)
    j.require(what + ": volee says that it does not know where it is", doubt, agent.read())
    j.say("MEASURE {}: the person reads: {}".format(what, doubt))
    j.check(what + ": nothing was started in its place", not agent.running(), agent.running())
    said = agent.tune().stdout
    j.check(what + ": it says how to let it go", "--cancel" in said, said)
    j.volee("tell", agent.name, "Reply with the single word " + word)
    ended = agent.tune("--cancel")
    j.check(what + ": the person lets it go", ended.returncode == 0, ended.stdout + ended.stderr)
    # In the Journal: nothing runs, so the agent leaves the lists and `volee tune` with them.
    failed = agent.name + ": NOT changed, and it does not run: the person said that it is gone"
    since = time.time()
    j.check(what + ": the change ends as failed",
            j.wait(lambda: any(failed in m for m in journal(j)), 30, 0.2), journal(j)[-4:])
    j.say("MEASURE {}: it ended {:.1f} s after the person said that it is gone".format(
        what, time.time() - since))
    time.sleep(20)
    j.say("MEASURE {}: it is listed: {}".format(what, bool(agent.row())))
    agent.tune()
    closed = j.volee("mission", "close", agent.name, "--undone", "1", "--dry-run")
    j.say("MEASURE {}: closing its mission -> {} {}".format(
        what, closed.returncode, (closed.stdout + closed.stderr).strip()[:600]))
    j.check(what + ": nobody started it again", not agent.running(), agent.running())
    j.check(what + ": what was written to it was handed to nobody", rows(
        j, "SELECT COUNT(*) FROM hook_events WHERE event = 'UserPromptSubmit' AND payload LIKE ?",
        "%" + word + "%")[0][0] == 0)
    j.check(what + ": the Journal says it", any("said that it is gone" in m for m in journal(j)),
            journal(j)[-4:])


def mode(j, repo, n):
    """The person chose a mode, then takes another one in the session: a change, another change and a
    resume leave it, and volee says it each time."""
    what, name = "mode {}".format(n), "{}-mode{}".format(j.prefix, n)
    launch(j, "lead", name, READY, "--repo", repo)
    agent = Tuned(j, name, repo)
    agent.tune("--permission-mode", "acceptEdits", "--yes")
    j.require(what + ": it is back", agent.becomes("back", "failed").get("state") == "back")
    agent.recalls(what)
    agent.ran_with(what, mode="acceptEdits")
    pane = j.window([j.claude_program, "attach", agent.now().session_id[:8]], cwd=repo,
                    name="mode{}".format(n))
    time.sleep(6)
    pane.keys("BTab")
    pane.show("another mode is taken in the session")
    pane.keys("ctrl+z")
    agent.recalls(what + ", in the session")
    ends = "SELECT payload FROM hook_events WHERE session_id = ? AND event = 'Stop' ORDER BY seq"
    taken = json.loads(rows(j, ends, agent.now().session_id)[-1][0]).get("permission_mode")
    j.require(what + ": the session is in another mode", taken not in (None, "acceptEdits"), taken)
    for effort in ("medium", "high"):
        step = "{}, effort {}".format(what, effort)
        moved = agent.read().get("mode_moved") or {}
        j.check(step + ": volee says that the mode was changed",
                (moved.get("chosen"), moved.get("now")) == ("acceptEdits", taken), moved)
        agent.tune("--effort", effort, "--yes")
        j.require(step + ": it is back", agent.becomes("back", "failed").get("state") == "back")
        agent.recalls(step)
        agent.ran_with(step, effort=effort, mode=taken)
    session = agent.now().session_id
    # The second time, Claude Code does not know the session any more: as after a restart of the
    # machine, it is started from its conversation. A lead has no worktree to lose.
    for how in ("stopped", "taken out"):
        j.run([j.claude_program, "stop", session[:8]])
        j.wait(lambda: not agent.running(), 30, 0.5)
        if how == "taken out":
            j.run([j.claude_program, "rm", session[:8]])
        time.sleep(7)
        done = j.volee("resume", session)
        back = j.wait(agent.running, 40, 1)
        j.say("MEASURE {}, {}: volee resume -> {} {}".format(
            what, how, done.returncode, (done.stdout + done.stderr).strip()[:200]))
        if back:
            agent.recalls("{}, {} and resumed".format(what, how))
            agent.ran_with("{}, {} and resumed".format(what, how), effort="high", mode=taken)


def typed(j, repo, n):
    """A measure for ADR 0067: nobody knows it yet."""
    agent, words = worker(j, repo, "typed{}".format(n)), "unsent{}".format(n)
    pane = j.window([j.claude_program, "attach", agent.first[:8]], cwd=repo,
                    name="typed{}".format(n))
    time.sleep(6)
    pane.type(words)
    j.require("typed {}: the words are in the prompt".format(n), words in pane.screen())
    agent.tune("--effort", "high", "--yes")
    agent.becomes("back", "failed")
    pane.show("the terminal that was attached")
    after = j.window([j.claude_program, "attach", agent.now().session_id[:8]], cwd=repo,
                     name="after{}".format(n))
    time.sleep(6)
    after.show("the agent after the change")
    j.say("MEASURE typed {}: the words are still in the prompt: {}".format(
        n, words in after.screen()))


def cache(j, repo, n):
    what = "cache {}".format(n)
    agent = worker(j, repo, "cache{}".format(n), model="opus")
    agent.tune("--effort", "medium", "--yes")
    agent.becomes("back", "failed")
    agent.recalls(what)
    usage = [(e.get("message") or {}).get("usage") or {} for e in agent.now().transcript()
             if e.get("type") == "assistant"]
    last = usage[-1] if usage else {}
    j.say("MEASURE {}: read from the cache {}, written to it {}".format(
        what, last.get("cache_read_input_tokens"), last.get("cache_creation_input_tokens")))


def run(j, plan=None):
    """The cases of `plan`, [(name, times)], or without one those the person chose."""
    plan = plan or [(name, int(os.environ.get("REPEAT", "3")))
                    for name in os.environ.get("CASES", CASES).split(",")]
    repo = j.scratch_repository("alone")
    J.write_claude_json(j.claude_config, [j.workdir, repo])
    j.sandbox_path = repo
    j.config("agents = { poll_interval = 2 },\n")
    j.volee("repos", "add", repo)
    j.require("the journey's daemon starts", j.start_daemon())
    cases = {"proof": proof, "lead": lead, "coordinator": coordinator, "worker": worker_changes,
             "busy": busy, "letter": letter, "killed": killed, "unknown": unknown, "stranger": stranger,
             "rights": rights, "window": window, "ctrlx": ctrlx, "typed": typed, "cache": cache,
             "pushed": pushed, "gone": gone, "mode": mode}
    for name, times in plan:
        for n in range(1, times + 1):
            j.say("######## {} {}".format(name, n))
            try:
                cases[name](j, repo, n)
            except J.Stop:
                j.say("{} {} stopped there; the next one starts".format(name, n))
    for line in journal(j):
        j.say("journal: " + line)


if __name__ == "__main__":
    J.main("tune", run, description=__doc__)
