"""A volee of its own, with real agents: small ones, on the test account of the journeys.

    python3 docs/films/sandbox.py --volee <binary>

It reads one line of JSON at a time, `["worker", "shop-api", "install-guide", "…"]`, does it, and answers with a line
that starts with `@@`. The end of its input stops everything it started. The harness of the journeys
keeps the account, the files and the daemon of the person out of reach.
"""
import json
import os
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../journeys"))
import fence  # noqa: E402
import journey as J  # noqa: E402
import nomux  # noqa: E402

REPOSITORY = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../.."))
# All that a trial may read in the home of the person: this checkout, Claude Code, the test token.
NEEDED = [REPOSITORY, J.TOKEN_FILE, os.path.join(J.REAL_HOME, ".local", "share", "claude")]
# What each run tries to read first, and may not.
PRIVATE = [J.REAL_HOME, *(os.path.join(J.REAL_HOME, name) for name in (
    "Documents", "Developer", ".claude", ".config/volee", ".local/state/volee"))]


def closed(protected, tag, canary, allowed=(), rules=fence.rules):
    """The fence of the journeys, and one thing more: the home of the person cannot be read. An agent
    that looks for projects finds those of the trial, and no other."""
    more = ["(deny file-read-data (subpath {}) (with no-log))".format(fence.quoted(fence.real(J.REAL_HOME)))]
    more += ["(allow file-read-data (subpath {}))".format(fence.quoted(fence.real(path))) for path in NEEDED]
    return rules(protected, tag, canary, allowed) + "\n".join(more) + "\n"


fence.rules = closed


def refused(path):
    """The system refuses to read it, or it is not there."""
    try:
        os.listdir(path)
    except (PermissionError, FileNotFoundError):
        return True
    return False

# What the agents may do without asking: change the files of their own copy, commit, and tell volee.
MAY = ["Edit", "Write", "Read"] + ["Bash({}:*)".format(word) for word in (
    "cd", "git", "grep", "cat", "head", "tail", "ls", "volee",
    # What a small agent adds to a line of git: when one word of it is not allowed, the whole line is judged
    # again, and the rebase volee asks for was refused two times out of three.
    "echo", "printf", "pwd", "npm", "node", "wc", "od", "sed", "sort", "true", "test")]


class Sandbox:
    def __init__(self, j):
        self.j = j
        self.place = j.home

    def _git(self, project, *args):
        done = self.j.run(["git", "-C", self._path(project), *args], env=self.j.env)
        if done.returncode != 0:
            raise RuntimeError("git: " + done.stderr)
        return done.stdout

    def _path(self, project):
        return os.path.join(self.j.home, project)

    def project(self, name, files, known=True):
        """A project in the home folder of the trial. volee knows it, or has to find it."""
        os.makedirs(self._path(name))
        for file, text in files.items():
            J.write_text(os.path.join(self._path(name), file), text)
        self._git(name, "init", "-q", "-b", "main")
        self.commit(name, {}, "First commit")
        self.j.roots.append(self._path(name))
        self.j._write_allowed()
        J.write_claude_json(self.j.claude_config, self.j.roots)
        if known:
            may = {"includeCoAuthoredBy": False, "permissions": {"allow": MAY + ["Bash({}:*)".format(self.j.binary)]}}
            J.write_text(os.path.join(self.j.claude_config, "settings.json"), json.dumps(may))
            self._volee("repos", "add", self._path(name))

    def starts_in(self, folder, model):
        """The first start, as the page says it: an empty folder, `claude` typed there once, yes, `/exit`.
        `model` is the one of the AI that looks for the projects."""
        self.j.env["VOLEE_SETUP_MODEL"] = model
        self.j._write_wrapper()
        place = self._path(folder)
        os.makedirs(place)
        self.j.roots.append(place)
        self.j._write_allowed()
        # Claude Code has been told to trust no folder yet.
        J.write_text(os.path.join(self.j.claude_config, ".claude.json"),
                     json.dumps({"hasCompletedOnboarding": True, "theme": "dark"}))
        pane = self.j.window(["sh", "-c", "claude; echo claude-ended; exec sleep 600"], cwd=place, cols=100, rows=40, name="claude")
        if not pane.sees("trust", timeout=40):
            raise RuntimeError("no question of trust: " + pane.screen())
        # The first answer is to leave.
        # A key that comes while the question is being drawn is lost: press until yes is chosen.
        for _ in range(10):
            if "❯ Yes" in pane.screen():
                break
            pane.keys("Down")
            time.sleep(0.7)
        else:
            raise RuntimeError("yes is not chosen: " + pane.screen())
        pane.keys("Enter")
        if not self.j.wait(lambda: "~/" + folder in pane.screen(), 20):
            raise RuntimeError("claude did not start: " + pane.screen())
        time.sleep(3)
        pane.type("/exit")
        pane.keys("Enter")
        if not pane.sees("claude-ended", timeout=20):
            raise RuntimeError("/exit did not end it: " + pane.screen())
        self.place = place
        # As on a machine where volee was never started.
        os.remove(self.j.config_file)

    def quiet(self):
        """Once volee wrote its choices: no sound and no notification of a trial."""
        self.j.config()

    def _proposed(self):
        return os.path.exists(os.path.join(self.j.state_dir, "setup-proposal.json")) and self._rests("volee setup")

    def settles(self, permission=False):
        """Until the AI of the first start asks the person something, or has handed over its list.
        With `permission`, a command it asks a yes for settles it too."""
        def settled():
            screen = self.ui.screen()
            # A command it may not run without a yes: the scene has no answer to that.
            if "Do you want to proceed?" in screen:
                if permission:
                    return True
                raise RuntimeError("the AI asks for a permission: " + screen)
            return "to navigate" in screen or self._proposed()
        if not self.j.wait(settled, 200, 1):
            raise RuntimeError("the AI neither asked nor handed over a list")

    def proposed(self):
        """Until the AI of the first start has handed over its list, and rests."""
        if not self.j.wait(self._proposed, 150, 1):
            raise RuntimeError("no list was handed over")

    def commit(self, project, files, message):
        """What somebody else commits in the project."""
        for file, text in files.items():
            J.write_text(os.path.join(self._path(project), file), text)
        # Never the copies of the agents, which are in the project's own folder.
        self._git(project, "add", "--", *(files or ["."]))
        self._git(project, "commit", "-q", "-m", message)

    def worker(self, project, name, task, mission=None):
        """One agent and its task: a mission of its name, or one more agent in an open `mission`."""
        self._volee("launch", "worker", self._path(project), name, task, "--model", "haiku",
                    "--effort", "low", "--permission-mode", "auto", *(["--mission", mission] if mission else []))

    def delivered(self, project, mission, count, *names):
        """Until the branch of the mission has so many commits, and these agents rest."""
        def there():
            done = self.j.run(["git", "-C", self._path(project), "rev-list", "--count", "main..mission/" + mission],
                              env=self.j.env)
            return int(done.stdout or 0) >= int(count) and all(self._rests(name) for name in names)
        if not self.j.wait(there, 220, 1):
            raise RuntimeError("the work of {} was not delivered".format(mission))

    def commits(self, project, name, count):
        """Until the agent has made so many commits, and rests."""
        branch = "mission/" + name

        def there():
            done = self.j.run(["git", "-C", self._path(project), "rev-list", "--count", "main.." + branch],
                              env=self.j.env)
            return int(done.stdout or 0) >= int(count) and self._rests(name)
        if not self.j.wait(there, 200, 1):
            raise RuntimeError("{} made no commit".format(name))

    def answers(self, name):
        """Until the agent that was just written to has worked, and rests again."""
        self.j.wait(lambda: not self._rests(name), 20, 0.3)
        if not self.j.wait(lambda: self._rests(name), 150, 1):
            raise RuntimeError("{} did not answer".format(name))

    def _rests(self, name):
        return any(one.get("name") == name and one.get("status") == "idle"
                   for one in self.j.claude_sessions())

    def opens(self, columns, rows, theme):
        """volee, in a terminal of its own: where to read it."""
        J.write_text(os.path.join(self.j.config_dir, "tui.json"),
                     json.dumps({"theme": theme, "background": "theme"}))
        pane = nomux.interface(self.j, cwd=self.place, cols=columns, rows=rows)
        self.j.tmux("set", "-g", "status", "off")
        self.j.tmux("set", "-sg", "escape-time", "0")
        self.j.tmux("resize-window", "-t", pane.window, "-x", str(columns), "-y", str(rows))
        self.ui = pane
        socket = self.j.tmux("display-message", "-p", "#{socket_path}").stdout.strip()
        return {"socket": socket, "window": pane.window}

    def _volee(self, *words):
        done = self.j.volee(*words)
        if done.returncode != 0:
            raise RuntimeError("volee {}: {}".format(words[0], done.stdout + done.stderr))


def run(j):
    j.require("the home of the person cannot be read", all(map(refused, PRIVATE)))
    # `~` is the home of the trial for the agents too, where the journeys leave them the person's.
    J.render_shim(j.claude_program, j.claude_real, os.path.join(j.workdir, "allowed.json"), j.workdir, home=j.home)
    # The names of the agents are read in the films: they carry no mark of the journeys.
    j.prefix = ""
    j._write_allowed()
    j.require("the daemon of the sandbox starts", j.start_daemon())
    sandbox = Sandbox(j)
    print("@@" + json.dumps({"folder": j.workdir}), flush=True)
    for line in sys.stdin:
        verb, *words = json.loads(line)
        if verb.startswith("_"):
            raise ValueError(verb)
        print("@@" + json.dumps(getattr(sandbox, verb)(*words) or {}), flush=True)


J.main("films", run, description=__doc__)
