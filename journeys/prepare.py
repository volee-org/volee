"""Prepare: a small bun project gets its packages before its agent, once the person agreed.

A project of the run's own, with a `bun.lock` and one package that is a folder of the project
(no network). `p` in Worktrees shows the exact commands, which run no script, the scripts of the
project, that `i` adds, and the names of the local files; a production file is not offered. Nothing runs until `y`. Then a worker (haiku) starts in a
worktree that was prepared first: its packages, the script's file and the chosen local file are
there before its session starts. The worker tries to change what was agreed to and is refused.
A commit changes a script: the next worker waits and nothing ran, the person reads the change
and says yes; the new script fails, its reason is on screen and no agent started; `s` starts it
without. A third commit makes the script last: `c` stops it, no process is left, and `x` gives
the launch up, with its worktree and its branch. Proved by the disk, git, the process table and
Claude Code's own list.

    python3 journeys/prepare.py
"""
import json
import os
import time

import common as C
import journey as J
from common import choose, listed, listed_session, of_another_run, processes, to_field

SIZES = ((80, 24), (100, 30), (190, 50))


def run(j):
    app = j.scratch_repository("app")
    J.write_claude_json(j.claude_config, [j.workdir, app])

    def git(*args):
        return j.run(["git", "-C", app, *args], env=j.env)

    def script(command, message):
        J.write_text(os.path.join(app, "package.json"), json.dumps({
            "name": "app", "private": True, "scripts": {"postinstall": command},
            "dependencies": {"left": "file:./left"}}, indent=2) + "\n")
        git("commit", "-qam", message)

    J.write_text(os.path.join(app, "left", "package.json"),
                 '{"name": "left", "version": "1.0.0"}\n')
    J.write_text(os.path.join(app, ".gitignore"), "node_modules\n.env*\nmade.txt\n.claude\n")
    J.write_text(os.path.join(app, "package.json"), "{}\n")
    git("add", "-A")
    script("sleep 12 && echo made > made.txt", "feat: a bun project")
    done = j.run(["bun", "install", "--lockfile-only"], env=j.env, cwd=app)
    j.require("bun writes the lock file", os.path.isfile(os.path.join(app, "bun.lock")),
              done.stderr)
    git("add", "-A")
    git("commit", "-qm", "chore: the lock file")
    J.write_text(os.path.join(app, ".env.local"), "TOKEN=journey-secret\n")
    for n in range(10, 20):
        J.write_text(os.path.join(app, ".env.part-{}".format(n)), "PART={}\n".format(n))
    J.write_text(os.path.join(app, ".env.production"), "TOKEN=journey-production\n")
    j.volee("repos", "add", app)
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface(cwd=app)
    j.require("the Tree is up", C.up(ui))

    def sizes(title, *needles, short=()):
        """At each size; under 100 columns, the state is said in the words of `short`."""
        for cols, rows in SIZES:
            j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
            time.sleep(0.8)
            j.check("{}, readable at {}x{}".format(title, cols, rows),
                    ui.sees(*(short if short and cols < 100 else needles), timeout=4), ui.screen())
            ui.show("{}, {}x{}".format(title, cols, rows))

    def tree(name):
        return os.path.join(app, ".claude", "worktrees", name)

    def agree():
        """What the person types: the first call shows it, the second agrees to that."""
        shown = j.volee("prepare", "agree", app).stdout
        code = shown.rsplit("--shown ", 1)[-1].split()[0]
        return shown, j.volee("prepare", "agree", app, "--shown", code)

    # ---- the person agrees ------------------------------------------------------------
    C.show(ui, "Worktrees")
    j.require("Worktrees lists the main checkout", ui.sees("main", timeout=20))
    ui.keys("p")
    j.require("p shows the exact command", ui.sees("COMMANDS", "bun install --frozen-lockfile"))
    sizes("what prepares the project", "bun install", "y agree")
    j.check("it runs no script, and names the one the project has",
            ui.sees("--ignore-scripts", "do not run", "postinstall: sleep 12 && echo made > made.txt")
            and "THAT RUN WITH THEM" not in ui.screen(), ui.screen())
    ui.keys("i")
    j.check("i adds it, and says what that trusts",
            ui.sees("SCRIPTS OF THE PROJECT THAT RUN WITH THEM", "trust what agents commit"),
            ui.screen())
    sizes("with the install scripts", "without the scripts")
    ui.keys("i")
    j.check("i again takes it away", ui.sees("--ignore-scripts"), ui.screen())
    ui.keys("i")
    shown = ui.screen()
    j.check("the local file is offered by name", "[ ] .env.local" in shown, shown)
    j.check("the production one is not, and nothing they hold is shown",
            ".env.production" not in shown and "journey-" not in shown)
    first = j.volee("prepare", "agree", app)
    j.check("`agree` alone shows it, and keeps nothing",
            "bun install --frozen-lockfile" in first.stdout and "--shown" in first.stdout
            and "You agreed" not in j.volee("prepare", "show", app).stdout, first.stdout)
    mine = j.volee("prepare", "agree", app, "--run", "bun install --frozen-lockfile --silent")
    j.check("a command of one's own shows the scripts it may run",
            "YOUR COMMAND MAY RUN" in mine.stdout and "made.txt" in mine.stdout, mine.stdout)
    wrong = j.volee("prepare", "agree", app, "--shown", "000000000000")
    j.check("and refuses what was not just shown", wrong.returncode != 0, wrong.stdout)
    j.check("nothing ran", not os.path.exists(os.path.join(app, "node_modules")))
    # ---- a small window: other commands are read again, every file can be ticked --------
    j.tmux("resize-window", "-t", ui.window, "-x", "80", "-y", "24")
    ui.keys("G")
    j.require("G goes to the end", ui.lacks("COMMANDS"), ui.screen())
    ui.keys("i")
    j.check("i at the end goes back to the commands it changed",
            ui.sees("COMMANDS", "--ignore-scripts"), ui.screen())
    ui.keys("y")
    j.check("and y waits until they are read", ui.sees("There is more to read first"), ui.screen())
    ui.show("y before the end, 80x24")
    ui.keys("G", "i")
    j.require("i adds the scripts again", ui.sees("COMMANDS") and ui.lacks("--ignore-scripts"),
              ui.screen())
    ui.keys(*["Tab"] * 11, "Space")
    j.check("the eleventh local file can be ticked", ui.sees("[x] .env.part-19"), ui.screen())
    ui.show("the eleventh local file, 80x24")
    ui.keys("Space")
    j.check("and unticked", ui.sees("[ ] .env.part-19"), ui.screen())
    ui.keys("g")
    ui.keys("1", "G")
    j.check("1 ticks the local file", ui.sees("[x] .env.local"), ui.screen())
    j.tmux("resize-window", "-t", ui.window, "-x", str(SIZES[-1][0]), "-y", str(SIZES[-1][1]))
    time.sleep(0.8)
    ui.keys("y")
    j.require("y keeps it", ui.sees("is prepared before its agent"), ui.screen()[-800:])

    # ---- it works -----------------------------------------------------------------------
    one = j.prefix + "-one"
    C.back(ui)
    ui.keys("Space", "a", "w")
    j.require("the dialog opens on what is wanted", ui.sees("▸ what", "‹ choose ›"))
    ui.type("Run exactly this one shell command, then stop: {} prepare never {}".format(
        j.binary, app))
    choose(j, ui, "repository", "app")
    j.require("then its name", to_field(ui, "name"))
    ui.type(one)
    choose(j, ui, "model", "haiku")
    ui.keys("Enter")
    j.require("the worker says that its worktree is prepared",
              ui.sees("preparing", "bun install", timeout=30), ui.screen())
    ui.keys("Escape")
    C.to_tree(ui)
    j.check("no agent runs meanwhile", listed_session(j, one) is None)
    sizes("the card that is prepared", one, " prep")
    session = j.wait(lambda: listed_session(j, one), 90, 0.5)
    j.require("then its agent starts", session, ui.screen())
    j.ids.append(session.get("sessionId"))
    j._write_allowed()
    place = tree(one)
    started = session.get("startedAt") or 0
    j.check("its packages are there", os.path.exists(
        os.path.join(place, "node_modules", "left", "package.json")))
    made = os.path.join(place, "made.txt")
    j.check("the script ended before the agent started", os.path.exists(made)
            and (not started or os.path.getmtime(made) * 1000 <= started), started)
    j.check("the chosen local file was copied",
            J.read_text(os.path.join(place, ".env.local")) == "TOKEN=journey-secret\n")
    j.check("the production one was not", not os.path.exists(os.path.join(place, ".env.production")))
    j.check("the worktree is on its own branch",
            j.run(["git", "-C", place, "branch", "--show-current"], env=j.env).stdout.strip()
            == "mission/" + one)
    j.check("and it is the only worktree made",
            len(git("worktree", "list").stdout.splitlines()) == 2, git("worktree", "list").stdout)

    # ---- an agent cannot answer for the person -------------------------------------------
    agent = J.Agent(j, one, session.get("sessionId"), None) if hasattr(J, "Agent") else None
    if agent:
        j.wait(lambda: [c for c in agent.tool_calls("Bash")], 120, 2)
    # The daemon wrote down who asked; the choice did not move.
    log = os.path.join(j.state_dir, "logs", "daemon.log")
    refused = j.wait(lambda: "not the person, as far as volee can tell" in (J.read_text(log) or ""),
                     120, 2)
    j.check("the worker tried to say never, and was refused", refused,
            (J.read_text(log) or "")[-800:])
    j.check("what was agreed to still is",
            "You agreed" in j.volee("prepare", "show", app).stdout)

    # ---- a commit changes what runs: the person is asked again ----------------------------
    script("echo no compiler >&2; exit 3", "chore: another script")
    two = j.prefix + "-two"
    said = j.volee("launch", "worker", app, two, "Reply with the single word ok. Use no tool.",
                   "--model", "haiku")
    j.check("the launch comes back at once", "preparing" in said.stdout, said.stdout + said.stderr)
    j.require("the next worker waits for the person",
              ui.sees("needs your yes", timeout=30), ui.screen())
    j.check("nothing ran in its worktree", not os.path.exists(os.path.join(tree(two), "node_modules")))
    j.check("no agent started", listed_session(j, two) is None)
    said = j.volee("prepare", "show", "--agent", two).stdout
    j.check("`show --agent` says what changed, before any yes",
            "WHAT CHANGED" in said and "echo no compiler" in said, said)
    j.require("it is selected", C.find(ui, two), ui.screen())
    C.to_tree(ui)
    sizes("the worker that waits", "needs your yes", short=[two, "◉ your yes?"])
    ui.keys("Enter")
    j.require("Enter says what changed", ui.sees("postinstall in package.json"), ui.screen())
    sizes("what changed", "This changed since you agreed")
    time.sleep(1)
    ui.keys("Enter")
    j.require("Enter shows the new script", ui.sees("echo no compiler"), ui.screen())
    sizes("the new script", "y agree")
    time.sleep(1)
    ui.keys("G")
    ui.keys("y")

    # ---- it fails, and the agent does not start --------------------------------------------
    j.require("the new script fails, and the card says so",
              ui.sees("did not start", timeout=60), ui.screen())
    ui.keys("Escape")
    C.to_tree(ui)
    sizes("the failure", "did not start", short=[two, "✗ no start"])
    ui.keys("Enter")
    j.require("its window has the reason", ui.sees("exit code 3"), ui.screen())
    sizes("the reason of the failure", "exit code", "r try again")
    j.check("no agent started", listed_session(j, two) is None)
    j.check("`volee ls` says it too", "did not start" in j.volee("ls").stdout, j.volee("ls").stdout)
    time.sleep(1)
    ui.keys("s")
    session = j.wait(lambda: listed_session(j, two), 90, 1)
    j.require("s starts it without", session, ui.screen())
    j.ids.append(session.get("sessionId"))
    j._write_allowed()
    j.check("and its card is that of an agent", j.wait(
        lambda: (listed(j).get(two) or {}).get("alive"), 60), listed(j).get(two))

    # ---- stopped, then given up ------------------------------------------------------------
    marker = "sleep 3{}".format(int(j.id[:3], 16) % 900 + 100)
    script(marker, "chore: a long script")
    three = j.prefix + "-three"
    shown, done = agree()
    j.check("agreeing by command says what runs", marker in shown and done.returncode == 0,
            shown + done.stdout + done.stderr)
    # How many wait before this one is launched: the first worker, whose command volee refused, may
    # say that it waits for the person or end its turn, as the model chooses. Read as late as can be.
    before = C.waiting(ui)
    j.volee("launch", "worker", app, three, "Reply with the single word ok.", "--model", "haiku")
    j.require("the long script runs", j.wait(lambda: processes(marker), 60, 0.5), ui.screen())
    ui.keys("Escape")
    j.require("it is selected", C.find(ui, three), ui.screen())
    ui.keys("Enter")
    j.require("Enter shows it", ui.sees("prepare " + three, "c stop it"), ui.screen())
    time.sleep(1)
    ui.keys("c")
    j.require("c stops it", ui.sees("You stopped it", timeout=20), ui.screen())
    j.check("no process of it is left", j.wait(lambda: not processes(marker), 10),
            processes(marker))
    ui.show("a preparation that was stopped")
    ui.keys("Escape")
    C.to_tree(ui)
    stays = ui.sees("stopped by you")
    after, screen = C.waiting(ui), ui.screen()
    # The top line names who waits while they fit: this screen is wide, and two names are expected.
    names = next((line for line in screen.splitlines() if "for you" in line), "").split("for you", 1)[-1]
    j.say("{} waited before the third worker was launched, {} wait now".format(before, after))
    if after > before + 1:  # Another one began to wait meanwhile: said, and not held against it.
        j.say("NOTE: more wait than the stopped one adds; the top line names: " + names.strip())
    j.check("its card stays, and counts among what waits",
            stays and three in names and after >= before + 1 and "ended session" not in screen,
            screen)
    ui.show("the card of one that was stopped")
    ui.keys("Enter")
    j.require("Enter opens it again", ui.sees("x give"), ui.screen())
    time.sleep(1)
    ui.keys("x")
    j.check("x gives it up, with its empty worktree", j.wait(
        lambda: not os.path.exists(tree(three)), 30), ui.screen())

    def branches():
        return git("branch", "--format=%(refname:short)").stdout.split()

    # git takes the folder away first, then the branch.
    j.check("and its branch",
            j.wait(lambda: "mission/" + three not in branches(), 10), branches())

    # ---- volee stops while it prepares ---------------------------------------------------------
    four = j.prefix + "-four"
    j.volee("launch", "worker", app, four, "Reply with the single word ok.", "--model", "haiku")
    j.require("another long one runs", j.wait(lambda: processes(marker), 60, 0.5), ui.screen())
    j.volee("daemon", "stop")
    j.check("stopping volee stops it", j.wait(lambda: not processes(marker), 15), processes(marker))
    j.volee("daemon", "start")
    ui.keys("Escape")
    j.require("the last one is selected", C.find(ui, four, timeout=60), ui.screen())
    C.to_tree(ui)
    j.require("volee is back, and it asks", ui.sees("did not start", timeout=60), ui.screen())
    sizes("cut by volee", "did not start", short=[four, "✗ no start"])
    ui.keys("Enter")
    j.check("its window says why", ui.sees("volee stopped while it ran", "r try again"), ui.screen())
    ui.show("a preparation volee cut")
    time.sleep(1)
    ui.keys("x")
    j.check("x gives it up too", j.wait(lambda: not os.path.exists(tree(four)), 30), ui.screen())
    j.check("the worktrees of the two agents stay",
            os.path.isdir(tree(one)) and os.path.isdir(tree(two)))
    j.check("no secret is in volee's log", "journey-secret" not in (J.read_text(log) or ""))
    left = [line for line in processes("launch-prepared")
            if j.binary in line and not of_another_run(j, line)]
    j.check("nobody waits any more", not left, left)
    ui.keys("Escape", "Escape")


if __name__ == "__main__":
    J.main("prepare", run, description=__doc__)
