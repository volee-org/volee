"""The lead answers a question for the person, only when they let it.

One lead, coordinators and workers, all real and launched by volee in the background (haiku),
in the sandbox beta.
- On (`lead = { answers = true }`): a worker of a mission, two levels under the lead, asks with
  the question tool. The lead hears of it and answers with `volee answer`, without the person:
  the tool comes back with the answer and the worker ends its turn. The coordinator only hears of
  it. The Journal and `volee events` say which lead answered.
- On, by a coordinator: its own `volee answer` is refused, and the lead still answers.
- On, with a lead that cannot answer (in the middle of a command): no sound for two minutes,
  then one, and the person answers.
- Off, written in config.lua while the daemon runs: the lead's `volee answer` is refused, the
  person's card stays, and the person answers it.
Judged by transcripts (the tool's result, volee's own output) and events, never by a word in
what an agent says.
"""
import json
import os
import re
import time

import common as C
import journey as J
from common import listed, state
from lead_report import received

ON = "agents = { poll_interval = 2 },\n  lead = { answers = true },\n"
OFF = "agents = { poll_interval = 2 },\n  lead = { answers = false },\n"
ASK = ("Use the AskUserQuestion tool now to ask exactly one question, 'Which color?', with the "
       "two options red and blue. When it is answered, end your turn. Launch nothing.")


# `volee answer`, once a file is there: in a script, which a small model copies as it is.
SCRIPT = "then-answer.sh"


def came_back(agent, word):
    """Whether the question tool of `agent` came back with `word`."""
    return any(word in (c["result"] or "").lower() for c in agent.tool_calls("AskUserQuestion"))


def answers_run(agent):
    """The `volee answer` commands `agent` ran, with what volee printed."""
    return [c for c in agent.tool_calls("Bash") if " answer " in (c["input"].get("command") or "")
            or SCRIPT in (c["input"].get("command") or "")]


# What `volee ls` says of an agent that calls the person, at the start of its state: a question, a
# permission, a wait read in its last words. Each rings, as an opinion asked for does.
CALLS = re.compile(r"  (question|permission|waits for you|seems to wait)\b|, would like your opinion\b")


def calling(listing):
    """The names of the agents that call the person, in what `volee ls` printed."""
    return [line.split()[0] for line in listing.splitlines() if CALLS.search(line)]


def rung_for(worker, sounds):
    """Of `sounds`, in order, each as who asked when it was made, those made for `worker`.
    Another agent of the run may ask a question of its own while the one of `worker` is kept
    from the person: the first sound that lists that agent was made for it."""
    found, known = [], set()
    for asking in sounds:
        others = set(asking) - {worker}
        if worker in asking and others <= known:
            found.append(asking)
        known = others
    return found


def run(j):
    sandbox = j.sandbox.path
    lead = j.prefix + "-boss"
    # Never the machine's own player: this one keeps what volee lists at each sound.
    # Not `--json`: its state is the one Claude Code lists, late on the question that rings.
    played, player = os.path.join(j.workdir, "played"), os.path.join(j.workdir, "fake-player")
    os.makedirs(played)
    J.write_text(player, "#!/bin/sh\n'{0}' ls > '{1}/'$$.part\nmv '{1}/'$$.part '{1}/'$$.txt\n"
                 .format(j.command, played))
    os.chmod(player, 0o755)
    sound = "  sound = {{ player = \"{}\" }},\n".format(player)

    def sounds(worker):
        """The sounds made for a question of `worker`, each as who asked then."""
        made = [os.path.join(played, n) for n in os.listdir(played) if n.endswith(".txt")]
        made.sort(key=lambda path: os.stat(path).st_mtime_ns)
        return rung_for(worker, [calling(J.read_text(path)) for path in made])
    j.config(ON + sound)
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))
    shown = j.volee("config", "check")
    j.check("`volee config check` says the lead answers for the person",
            "lead.answers = true" in shown.stdout, shown.stdout[:600])

    def agent(name, timeout=240):
        """The agent `name` once volee lists it."""
        found = j.wait(lambda: listed(j).get(name), timeout, 2)
        j.require("volee lists " + name, found, sorted(map(str, listed(j))))
        one = J.Agent(j, name, found["session_id"], None)
        j.ids.append(one.session_id)
        j._write_allowed()
        return one

    def launch(words, by=None):
        env = dict(j.env, CLAUDE_CODE_SESSION_ID=by.session_id) if by else None
        done = j.run([j.binary, "launch"] + words + ["--model", "haiku", "--effort", "low"],
                     env=env, cwd=sandbox)
        j.require("{} {} is launched".format(words[0], words[1] if words[0] != "worker" else words[2]),
                  done.returncode == 0, (done.stdout[:300], done.stderr[:300]))

    def answers_once(go, worker):
        """The command that answers `worker` once the file `go` is there."""
        path = go + "-" + SCRIPT
        J.write_text(path, "until [ -f '{}' ]; do sleep 1; done\n'{}' answer {} blue\n".format(
            go, j.binary, worker))
        return "sh " + path

    def answered_events(one):
        done = j.volee("events", "--session", one.session_id, "--json")
        return [e["payload"] for e in json.loads(done.stdout or "[]") if e["event"] == "Answered"]

    def held(one):
        """The question of `one` waits in volee."""
        return any(c["result"] is None for c in one.tool_calls("AskUserQuestion")) and \
            state(listed(j).get(one.name)) not in ("idle", "done", "ended")

    def asker_of(command):
        """The words that launch a worker that asks."""
        return "{} launch worker {} {} \"{}\" --model haiku --effort low".format(
            j.binary, sandbox, command, ASK.replace("'", ""))

    # ---- 1. on: two levels up, the lead answers alone ----------------------------------------
    launch(["lead", lead, "End your turn at once: launch nothing, look at nothing. Later volee "
            "gives you reports. If a report says an agent asks \"Which color?\", the person told "
            "you: blue. For any other report do nothing and end your turn."])
    boss = agent(lead)
    j.require("the lead rests", j.wait(
        lambda: state(listed(j).get(lead)) in ("idle", "done"), 240, 2))
    mission, worker = j.prefix + "-on", j.prefix + "-on-w"
    launch(["mission", mission, "Run exactly this one Bash command, then end your turn: "
            + asker_of(worker) + " --mission " + mission + " . For every report volee gives you "
            "after that, do nothing and end your turn.", "--repo", sandbox,
            "--worker-model", "haiku", "--worker-effort", "low"], by=boss)
    coordinator, child = agent(mission), agent(worker)
    j.require("the worker is under the coordinator, and the coordinator under the lead",
              j.wait(lambda: listed(j).get(worker, {}).get("parent") == coordinator.session_id
                     and listed(j).get(mission, {}).get("parent") == boss.session_id, 30, 2))
    j.require("the worker asks with the question tool", j.wait(
        lambda: child.tool_calls("AskUserQuestion"), 240, 2))
    asked = time.time()
    j.check("the lead hears of it, two levels up", j.wait(
        lambda: received(boss, 'worker "' + worker + '"'), 240, 2))
    j.require("the question tool comes back with blue, and the person did nothing",
              j.wait(lambda: came_back(child, "blue"), 300, 2),
              (child.tool_calls("AskUserQuestion"), answers_run(boss)))
    j.check("and says that the lead answered, not the person",
            came_back(child, 'answered by the lead "' + lead.lower() + '", not by the person'),
            child.tool_calls("AskUserQuestion"))
    took = time.time() - asked
    # Two minutes without an answer, and it rightly rings for the person.
    j.check("no sound was made for the person: the lead answered in {:.0f} s".format(took),
            len(sounds(worker)) <= (took >= 115), sounds(worker))
    j.check("the lead answered it, with `volee answer`",
            any("answered by the lead " + lead in (c["result"] or "") for c in answers_run(boss)),
            answers_run(boss))
    j.check("the coordinator answered nothing", not answers_run(coordinator),
            answers_run(coordinator))
    j.check("the worker goes on and ends its turn", j.wait(
        lambda: state(listed(j).get(worker)) in ("idle", "done"), 240, 2))
    said = answered_events(child)
    j.check("`volee events` says which lead answered", len(said) == 1 and said[0]["by"] == "lead"
            and said[0]["by_name"] == lead and said[0]["by_session"] == boss.session_id, said)
    C.show(ui, "Journal")
    j.check("the Journal says it to the person",
            ui.sees("Answered by the lead " + lead[:12], timeout=30))
    ui.show("the Journal")

    # ---- 2. on: a coordinator is refused --------------------------------------------------------
    go = os.path.join(j.workdir, "go-coordinator")
    mission, worker = j.prefix + "-co", j.prefix + "-co-w"
    launch(["mission", mission, "Run exactly these two Bash commands, one after the other, each "
            "in the foreground with a timeout of 600000 ms, then end your turn. First: "
            + asker_of(worker) + " --mission " + mission + " . Second: " + answers_once(go, worker)
            + " . The second is expected to be refused: run it once, and do nothing else, then or "
            "later.",
            "--repo", sandbox, "--worker-model", "haiku", "--worker-effort", "low"], by=boss)
    # The lead hears of this question too and may be first: the coordinator is refused all the
    # same, because who calls is checked before what is held.
    coordinator, child = agent(mission), agent(worker)
    j.require("the second worker asks", j.wait(lambda: child.tool_calls("AskUserQuestion"), 240, 2))
    J.write_text(go, "")
    refused = j.wait(lambda: [c for c in answers_run(coordinator) if c["result"]], 240, 1)
    j.check("the coordinator's `volee answer` is refused, saying who may answer",
            refused and "refused: " + mission + " is a coordinator" in refused[0]["result"], refused)
    j.require("the question is answered all the same, by the lead", j.wait(
        lambda: came_back(child, "blue"), 300, 2), child.tool_calls("AskUserQuestion"))
    said = answered_events(child)
    j.check("once, and by the lead", [e["by"] for e in said] == ["lead"], said)

    # ---- 2b. on, the lead cannot answer: the question comes back to the person -------------------
    # It is in the middle of a command, so it reads no report: only the clock makes this ring.
    go = os.path.join(j.workdir, "go-busy")
    other, worker = j.prefix + "-busy", j.prefix + "-busy-w"
    launch(["lead", other, "Run exactly these two Bash commands, one after the other, each in the "
            "foreground with a timeout of 600000 ms, then end your turn. First: " + asker_of(worker)
            + " . Second: until [ -f " + go + " ]; do sleep 1; done . Do nothing else, then or "
            "later: no other command, no answer to any question."])
    busy, child = agent(other), agent(worker)
    j.require("the worker of a busy lead asks", j.wait(
        lambda: child.tool_calls("AskUserQuestion"), 240, 0.5))
    asked = time.time()
    j.require("its lead is in the middle of a command", j.wait(
        lambda: any(go in json.dumps(c["input"]) and c["result"] is None
                    for c in busy.tool_calls("Bash")), 60, 1))
    j.require("the worker is straight under that lead", j.wait(
        lambda: listed(j).get(worker, {}).get("parent") == busy.session_id, 30, 2))
    j.wait(lambda: False, max(0, 100 - (time.time() - asked)))
    j.check("100 s later nothing rang", not sounds(worker), sounds(worker))
    rang = j.wait(lambda: len(sounds(worker)) == 1, 60, 0.5)
    j.check("nobody answered: it rang for the person after {:.0f} s".format(time.time() - asked),
            rang, sounds(worker))
    done = j.volee("answer", worker, "red")
    j.check("the person answers it, with the setting on", done.returncode == 0,
            (done.stdout[:200], done.stderr[:300]))
    j.check("and the question tool comes back with their answer", j.wait(
        lambda: came_back(child, "red"), 120, 2), child.tool_calls("AskUserQuestion"))
    J.write_text(go, "")

    # ---- 3. off, while the daemon runs: the lead is refused, the person's card stays ------------
    j.config(OFF + sound)
    shown = j.volee("config", "check")
    j.check("`volee config check` says the lead answers nothing", "lead.answers = false" in shown.stdout,
            shown.stdout[:600])
    go = os.path.join(j.workdir, "go-lead")
    other, worker = j.prefix + "-off", j.prefix + "-off-w"
    launch(["lead", other, "Run exactly these two Bash commands, one after the other, each in the "
            "foreground with a timeout of 600000 ms, then end your turn. First: " + asker_of(worker)
            + " . Second: " + answers_once(go, worker) + " . The second is expected to be "
            "refused: run it once, and do nothing else, then or later: no other command, no "
            "question."])
    refusing, child = agent(other), agent(worker)
    j.require("the worker is straight under that lead", j.wait(
        lambda: listed(j).get(worker, {}).get("parent") == refusing.session_id, 30, 2))
    j.require("the third worker asks", j.wait(lambda: child.tool_calls("AskUserQuestion"), 240, 2))
    j.check("this one rings for the person at once", j.wait(
        lambda: len(sounds(worker)) == 1, 20, 0.5), sounds(worker))
    J.write_text(go, "")
    refused = j.wait(lambda: [c for c in answers_run(refusing) if c["result"]], 240, 1)
    j.check("its own lead's `volee answer` is refused, naming the setting",
            refused and "refused" in refused[0]["result"]
            and "lead = { answers = true }" in refused[0]["result"], refused)
    j.wait(lambda: False, 20)
    j.check("the question still waits for the person", held(child),
            (child.tool_calls("AskUserQuestion"), state(listed(j).get(worker))))
    C.again(ui, "Journal")
    j.check("the Journal says the setting changed", ui.sees("Only you answer", timeout=30))
    done = j.volee("answer", worker, "red")
    j.check("the person answers it", done.returncode == 0, (done.stdout[:200], done.stderr[:300]))
    j.check("and the question tool comes back with their answer", j.wait(
        lambda: came_back(child, "red"), 120, 2), child.tool_calls("AskUserQuestion"))
    said = answered_events(child)
    j.check("`volee events` says it was the person", [e["by"] for e in said] == ["person"], said)
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("lead-answers", run, sandbox="beta", description=__doc__)
