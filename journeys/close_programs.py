"""Closing a mission stops the programs its agents left, and nobody else's.

A lead (haiku) starts a mission with one worker, whose task is to run a small program and
commit a file. The program detaches itself at once (its parent is process 1), so only what
volee and Claude Code put in its environment, and the worktree it works in, tie it to the
mission. The worker runs it a second time in `/`, as a service a command starts on demand
would be: its marks are the same, and nothing says whom it serves. The journey starts the
same program itself: as somebody else's, away from the worktree, and once a shell that waits
inside the worker's worktree, as a person would have one open. The person merges the work.
`volee mission close --dry-run` announces that it would stop the first, that the second and
the shell only seem left, with the command that stops them, and does not name the other;
nothing is stopped. The close stops the first and only it: the second and the shell live,
its worktree is kept and the report names both; no Claude Code process is among what it
stopped. The worker's work landed, so it leaves the list; Worktrees names the shell that keeps
its worktree, and neither `c` nor `volee tidy` removes it. The person ends their shell, shows
the worker again with `.`, and closes again by `space a c` on it: the
worktree goes. Proved by the process table, the disk and the command's report, never by an
agent's words.

    python3 journeys/close_programs.py
"""
import json
import os
import signal
import subprocess
import time

import common as C
import journey as J
import ours
from common import launch, listed, new_lead, pid_of, rest_for_good
from worktrees import row_of, select, unfold

# Built here, because macOS hides the environment of Apple's own programs. It ends by
# itself after fifteen minutes, whatever happens to the journey.
SOURCE = """
#include <stdio.h>
#include <unistd.h>
int main(int argc, char **argv) {
  if (argc < 2 || fork() != 0) return 0;
  setsid();
  if (fork() != 0) return 0;
  if (argc > 2 && chdir(argv[2]) != 0) return 1;
  FILE *file = fopen(argv[1], "w");
  if (!file) return 1;
  fprintf(file, "%d", (int)getpid());
  fclose(file);
  freopen("/dev/null", "r", stdin);
  freopen("/dev/null", "w", stdout);
  freopen("/dev/null", "w", stderr);
  sleep(900);
  return 0;
}
"""
NAME = "vj-left"


def row(pid):
    """`ppid command` of a process, empty when it is gone."""
    done = subprocess.run(["ps", "-o", "ppid=,command=", "-p", str(pid)],
                          capture_output=True, text=True, check=False)
    return done.stdout.strip()


def run(j):
    program = os.path.join(j.workdir, NAME)
    source = program + ".c"
    J.write_text(source, SOURCE)
    built = subprocess.run(["cc", "-o", program, source], capture_output=True, text=True, check=False)
    j.require("the program that outlives its agent is built", built.returncode == 0, built.stderr[:300])
    pids = {who: os.path.join(j.workdir, who + ".pid") for who in ("agent", "service", "other")}
    shells = []
    try:
        _run(j, program, pids, shells)
    finally:
        for file in pids.values():
            pid = J.read_text(file)
            left = pid and ours.known(pid, program)
            if left:
                ours.send(left, signal.SIGTERM)
        for shell in shells:
            if ours.send(shell, signal.SIGTERM):
                shell.wait(timeout=10)


def _run(j, program, pids, shells):
    sandbox = j.sandbox.path
    git = j.sandbox.git
    lead, mission, worker = j.prefix + "-boss", j.prefix + "-m", j.prefix + "-mw"
    branch = "mission/" + mission
    tree = os.path.join(sandbox, ".claude", "worktrees", mission)
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))
    # One file to run: a model can drop an argument of a longer command.
    both = os.path.join(j.workdir, "start.sh")
    J.write_text(both, "{0} {1} && {0} {2} /\n".format(program, pids["agent"], pids["service"]))
    task = ('Run exactly this one shell command, then stop and do nothing else: {} launch mission '
            '{} "Never release a worker. Launch exactly one worker named {} in the repository {} with this task: run '
            'this Bash command: sh {} , then create the file trials/{}.txt containing ok, run '
            'git add trials/{}.txt and git commit -m \'feat: add ok\'. Nothing else." '
            '--repo {} --model haiku --effort low --worker-model haiku --worker-effort low'
            ).format(j.binary, mission, worker, sandbox, both, worker, worker, sandbox)
    new_lead(j, ui, lead, task)
    launch(j, ui, lead)

    def agents():
        found = listed(j)
        return found if all(n in found for n in (lead, mission, worker)) else None
    found = j.wait(agents, 240, 2)
    j.require("volee lists the lead, the coordinator and the worker", found, sorted(listed(j)))
    for name in (mission, worker):
        j.ids.append(found[name]["session_id"])
    j._write_allowed()
    j.require("the worker committed on its branch", j.wait(
        lambda: git("rev-list", "--count", "main.." + branch).stdout.strip() == "1", 240, 2),
        git("log", "--oneline", "-3", branch).stdout)
    rest_for_good(j, "the mission rests for good, its coordinator told of its worker",
                  [mission, worker], [worker])

    # ---- what runs ------------------------------------------------------------------
    left = J.read_text(pids["agent"])
    j.require("the worker started the program", left)
    j.require("which detached itself: its parent is process 1",
              row(left).split()[:2] == ["1", program], row(left))
    service = J.read_text(pids["service"])
    j.require("and one that works in `/`, detached too",
              service and row(service).split()[:2] == ["1", program], row(service) if service else None)
    subprocess.run([program, pids["other"], "/"], check=True, env=j.person)
    j.require("somebody else runs the same program", j.wait(lambda: J.read_text(pids["other"]), 10))
    other = J.read_text(pids["other"])
    shell = subprocess.Popen(["sh"], cwd=tree, env=j.person, stdin=subprocess.PIPE)
    shells.append(shell)
    merged = git("merge", "--no-ff", "-m", "chore: merge " + worker, branch)
    j.require("the person merged the worker's branch", merged.returncode == 0, merged.stderr)

    # ---- said before anything is stopped ------------------------------------------------
    dry = j.volee("mission", "close", mission, "--dry-run")
    j.check("the dry run says that it would stop the agent's program",
            "Would stop, if it outlives its agent: {} (pid {}".format(NAME, left) in dry.stdout,
            dry.stdout[:1500] + dry.stderr[:300])
    j.check("that the shell only seems left, and how to stop it oneself",
            "nothing proves it: sh (pid {}".format(shell.pid) in dry.stdout
            and "kill {}".format(shell.pid) in dry.stdout, dry.stdout[:1500])
    j.check("so does what the worker started in `/`",
            "nothing proves it: {} (pid {}".format(NAME, service) in dry.stdout, dry.stdout[:1500])
    j.check("and it does not name somebody else's", "pid {}".format(other) not in dry.stdout, dry.stdout[:1500])
    j.check("nothing is stopped by it", bool(row(left)) and bool(row(other)) and shell.poll() is None)
    plan = json.loads(j.volee("mission", "close", mission, "--dry-run", "--json").stdout or "{}")
    names = [p["name"] for p in plan.get("ended", [])]
    j.check("no Claude Code, no volee and no tmux is among what it would stop",
            names and not any(n.startswith(("claude", "volee", "tmux", "node")) for n in names), names)

    # ---- the close ---------------------------------------------------------------------
    done = j.volee("mission", "close", mission)
    j.require("`volee mission close` closes the mission", done.returncode == 0, done.stderr[:600])
    j.say(done.stdout.strip())
    j.check("the agent's program is stopped", not row(left), row(left))
    j.check("and the report says so",
            "Stopped a program the mission had left: {} (pid {}".format(NAME, left) in done.stdout,
            done.stdout[:1500])
    j.check("what the worker started in `/` still runs, and the report shows it",
            bool(row(service)) and "pid {}".format(service) in done.stdout, done.stdout[:1500])
    j.check("somebody else's program still runs, and is not named",
            bool(row(other)) and "pid {}".format(other) not in done.stdout, done.stdout[:1500])
    j.check("the shell in the worktree still runs", shell.poll() is None)
    j.check("its worktree is kept, and the report names the shell",
            os.path.isdir(tree) and "Kept the worktree of " + mission in done.stdout
            and "sh (pid {}".format(shell.pid) in done.stdout, done.stdout[:1500])
    j.check("the lead still runs", pid_of(j, lead) is not None)

    # ---- its work landed: the agent leaves the list, Worktrees says why the rest stayed ----
    j.check("the worker leaves the list", j.wait(lambda: worker not in listed(j), 30), listed(j).get(worker))
    named = "sh (pid {}) runs in it".format(shell.pid)
    C.show(ui, "Worktrees")
    # What runs in a worktree is asked of the system for each of them: with other journeys beside,
    # the row was there after the 30 s this had (gate of 0.32.0), late and not missing.
    j.require("Worktrees lists its worktree, and names the shell that keeps it",
              j.wait(lambda: unfold(ui) or named in row_of(ui, branch), 120), ui.screen()[:3000])
    ui.show("Worktrees, with the shell inside")
    j.require("the cursor goes to its row", select(ui, branch))
    ui.keys("c")
    j.check("`c` does not remove it, and names the shell",
            ui.sees("Not removed: " + named, timeout=10), ui.screen()[-900:])
    refused = j.volee("tidy", mission)
    j.check("nor does `volee tidy`, for the same reason",
            refused.returncode != 0 and named in refused.stderr, refused.stdout + refused.stderr)
    j.check("the shell and the worktree are still there", shell.poll() is None and os.path.isdir(tree))

    # ---- the person ends their shell ------------------------------------------------------
    ours.send(shell, signal.SIGTERM)
    shell.wait(timeout=10)
    ui.keys("c")  # Refused by what was read before; that reads the list again.
    j.check("Worktrees then says that it can go",
            j.wait(lambda: "can go: merged into main" in row_of(ui, branch), 30), row_of(ui, branch))
    ready = j.volee("tidy", mission, "--dry-run")
    j.check("and `volee tidy --dry-run` that it would remove it",
            ready.returncode == 0 and os.path.isdir(tree), ready.stdout + ready.stderr)
    C.back(ui)
    # A closed mission is in History (ADR 0082): no agent of it is on the tree to select.
    ui.keys("H")
    j.require("History has the closed mission, and the worker it left is no longer in the list",
              ui.sees(mission, timeout=30) and worker not in listed(j), ui.screen())
    ui.keys("c")
    j.require("`c` on its line offers to tidy what the mission left",
              ui.sees("tidy what " + mission + " left?", "Would remove the worktree of: " + mission, timeout=60),
              ui.screen()[:3000])
    ui.show("the window that takes up what stayed")
    time.sleep(1)  # Closing removes things: Enter waits for half a second after the window says what.
    ui.keys("Enter")
    j.check("it says that it is at work", ui.sees("closing the mission", timeout=5, every=0.1))
    j.require("then what it did", ui.sees("Removed the worktree of: " + mission, timeout=90), ui.screen()[:3000])
    ui.show("what the second close did")
    ui.keys("Escape", "Escape")
    j.check("somebody else's program still runs after it", bool(row(other)))
    j.check("the worktree goes, with the branch volee created",
            not os.path.isdir(tree) and branch not in j.sandbox.read_branches(), sorted(j.sandbox.read_branches()))
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("close-programs", run, sandbox="alpha", description=__doc__)
