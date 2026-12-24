"""Close while a worker works, then when it is done, and past a frozen coordinator.

A lead (haiku) starts a mission with one worker that sleeps about 100 s, then commits a
file. While it works, `volee mission close` is refused ("is working", non-zero exit), with
and without `--frozen` (an agent at work always blocks), and the mission stays open. Once
the worker has finished and every agent rests, a coordinator that Claude Code still lists
as working although its newest hook is a stop (B1 of the essai of 2026-12-18) is closed
past only with `--frozen`: without it the refusal names the option. That case needs the
behaviour of Claude Code that was seen on 2.1.352 and not on 2.1.353; when this Claude
Code does not produce it, the check says "not applicable on this Claude Code version" and
does not fail. A question the coordinator asks the person refuses the close: that is checked,
then answered; when it keeps asking, the journey says "NOT PROVED" and stops there. Then `volee mission close`, with no option, closes the mission. Proved by
exit codes, `volee mission ls --all` and git, never by what an agent says.

    python3 journeys/close_frozen.py
"""
import json
import os

import journey as J
from common import Rest, claude_line, listed, new_lead, session_id, state


def run(j):
    sandbox = j.sandbox.path
    lead, mission, worker = j.prefix + "-boss", j.prefix + "-m", j.prefix + "-mw"
    branch = "worktree-" + worker
    git = j.sandbox.git
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", ui.sees("1 Tree"))

    task = ('Run exactly this one shell command, then stop and do nothing else: {} launch mission '
            '{} "Launch exactly one worker named {} in the repository {} with this task: run '
            'this Bash command: python3 -c \'import time; time.sleep(100)\' , then create the '
            'file trials/{}.txt containing ok, run git add trials/{}.txt and git commit -m '
            '\'feat: add ok\'. Nothing else. '
            'Never use your question tool, never close the mission: when the worker is done, '
            'end your turn." '
            '--repo {} --model haiku --effort low --worker-model haiku --worker-effort low'
            ).format(j.binary, mission, worker, sandbox, worker, worker, sandbox)
    new_lead(j, ui, lead, task)
    ui.keys("Enter")
    line = j.wait(lambda: claude_line(lead), 60)
    j.require("the lead's claude process runs", line)
    j.ids.append(session_id(line))
    j._write_allowed()
    ui.keys("Escape")

    def agents():
        found = listed(j)
        return found if all(n in found for n in (lead, mission, worker)) else None
    found = j.wait(agents, 240, 2)
    j.require("volee lists the lead, the coordinator and the worker", found, sorted(listed(j)))
    for name in (mission, worker):
        j.ids.append(found[name]["session_id"])
    j._write_allowed()

    # ---- a worker at work: refused, whatever the option -----------------------------
    j.require("the worker is working",
              j.wait(lambda: state(listed(j).get(worker)) == "working", 120, 1))
    plain = j.volee("mission", "close", mission)
    j.check("`volee mission close` is refused while the worker works: non-zero exit",
            plain.returncode != 0, plain.returncode)
    j.check("and it says why, on stderr: the worker \"is working\"",
            "is working" in plain.stderr and worker in plain.stderr, plain.stderr[:300])
    with_option = j.volee("mission", "close", mission, "--frozen")
    j.check("`--frozen` does not change it: an agent at work always blocks",
            with_option.returncode != 0 and "is working" in with_option.stderr,
            (with_option.returncode, with_option.stderr[:300]))
    j.check("the mission is still open", mission in j.volee("mission", "ls").stdout)

    # ---- the worker finishes ------------------------------------------------------------
    j.require("the worker committed on its branch", j.wait(
        lambda: git("rev-list", "--count", "main.." + branch).stdout.strip() == "1", 240, 2),
        git("log", "--oneline", "-3", branch).stdout)
    j.require("the worker rests", j.wait(lambda: state(listed(j).get(worker)) == "idle", 120, 2),
              state(listed(j).get(worker)))
    # The model may ask the person something all the same: a held question refuses the close,
    # which is checked here, then answered as a person would.
    for _ in range(2):
        if not j.wait(lambda: state(listed(j).get(mission)) == "needs-input", 40, 1):
            break
        asked = j.volee("mission", "close", mission)
        j.check("the coordinator asks a question: close refuses, and says so",
                asked.returncode != 0 and mission + " asks you a question" in asked.stderr,
                (asked.returncode, asked.stderr[:300]))
        told = j.volee("answer", mission, "Nothing more to do. End your turn, ask nothing else.")
        j.require("the question is answered", told.returncode == 0, told.stderr[:300])
    # Told of its worker, the coordinator rests for good, unless this Claude Code lists it as
    # working for ever: that is the next check, so nothing is required here.
    j.wait(Rest(j, [mission, worker], [worker]), 90, 1)

    last = j.volee("mission", "close", mission, "--dry-run")
    if last.returncode != 0 and mission + " asks you a question" in last.stderr:
        j.say("NOT PROVED: the coordinator keeps asking the person something, so this mission "
              "cannot be closed, which is right. Run this journey again for the rest.")
        ui.keys("q")
        return

    # ---- a coordinator that seems frozen, if this Claude Code makes one -------------------
    def frozen_listed():
        done = j.volee("mission", "close", mission, "--dry-run", "--json")
        try:
            return mission in (json.loads(done.stdout or "{}").get("frozen") or [])
        except (json.JSONDecodeError, AttributeError):
            return False
    if state(listed(j).get(mission)) == "working" and frozen_listed():
        refused = j.volee("mission", "close", mission)
        j.check("a coordinator listed as working after its Stop: close refuses and names --frozen",
                refused.returncode != 0 and "--frozen" in refused.stderr, refused.stderr[:300])
        j.check("the mission is still open", mission in j.volee("mission", "ls").stdout)
        closed = j.volee("mission", "close", mission, "--frozen")
        j.check("`--frozen` closes past it", closed.returncode == 0, closed.stderr[:300])
    else:
        j.say("the frozen check is not applicable on this Claude Code version: the coordinator "
              "is listed {} (B1 was not reproduced on 2.1.353)".format(
                  state(listed(j).get(mission))))
        before = j.volee("mission", "close", mission, "--dry-run", "--json")
        j.check("(not applicable on this Claude Code version) the dry run does not call for --frozen",
                before.returncode == 0 and not (json.loads(before.stdout or "{}").get("frozen")),
                before.stdout[:200])
        closed = j.volee("mission", "close", mission)
        j.check("once the worker is done, `volee mission close` with no option succeeds",
                closed.returncode == 0, (closed.returncode, closed.stderr[:300]))

    # ---- closed -------------------------------------------------------------------------------
    j.check("the mission no longer shows in `volee mission ls`",
            j.wait(lambda: mission not in j.volee("mission", "ls").stdout, 30))
    every = j.volee("mission", "ls", "--all")
    j.check("`volee mission ls --all` lists it, closed",
            mission in every.stdout and "CLOSED" in every.stdout, every.stdout[:300])
    j.check("the worker's branch is kept, and nothing was merged",
            branch in git("for-each-ref", "--format=%(refname:short)", "refs/heads").stdout.split()
            and git("rev-list", "--count", "main.." + branch).stdout.strip() == "1")
    again = j.volee("mission", "close", mission)
    j.check("closing a closed mission says so and changes nothing",
            again.returncode != 0 or "closed" in (again.stdout + again.stderr).lower(),
            (again.returncode, again.stderr[:200]))
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("close-frozen", run, sandbox="alpha", description=__doc__)
