"""A volee of its own, with real agents: small ones, on the test account of the journeys.

    python3 docs/films/sandbox.py --volee <binary>

It reads one line of JSON at a time, `["worker", "shop-api", "install-guide", "…"]`, does it, and answers with a line
that starts with `@@`. The end of its input stops everything it started. The harness of the journeys
keeps the account, the files and the daemon of the person out of reach.
"""
import json
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../journeys"))
import journey as J  # noqa: E402
import nomux  # noqa: E402

# What the agents may do without asking: change the files of their own copy, commit, and tell volee.
MAY = ["Edit", "Write", "Read"] + ["Bash({}:*)".format(word) for word in (
    "cd", "git", "grep", "cat", "head", "tail", "ls", "volee")]


class Sandbox:
    def __init__(self, j):
        self.j = j

    def _git(self, project, *args):
        done = self.j.run(["git", "-C", self._path(project), *args], env=self.j.env)
        if done.returncode != 0:
            raise RuntimeError("git: " + done.stderr)
        return done.stdout

    def _path(self, project):
        return os.path.join(self.j.home, project)

    def project(self, name, files):
        """A project in the home folder of the trial, that volee knows."""
        os.makedirs(self._path(name))
        may = {"includeCoAuthoredBy": False, "permissions": {"allow": MAY + ["Bash({}:*)".format(self.j.binary)]}}
        J.write_text(os.path.join(self.j.claude_config, "settings.json"), json.dumps(may))
        for file, text in files.items():
            J.write_text(os.path.join(self._path(name), file), text)
        self._git(name, "init", "-q", "-b", "main")
        self.commit(name, {}, "First commit")
        self.j.roots.append(self._path(name))
        self.j._write_allowed()
        J.write_claude_json(self.j.claude_config, self.j.roots)
        self._volee("repos", "add", self._path(name))

    def commit(self, project, files, message):
        """What somebody else commits in the project."""
        for file, text in files.items():
            J.write_text(os.path.join(self._path(project), file), text)
        # Never the copies of the agents, which are in the project's own folder.
        self._git(project, "add", "--", *(files or ["."]))
        self._git(project, "commit", "-q", "-m", message)

    def worker(self, project, name, task):
        self._volee("launch", "worker", self._path(project), name, task, "--model", "haiku",
                    "--effort", "low", "--permission-mode", "auto")

    def commits(self, project, name, count):
        """Until the agent has made so many commits, and rests."""
        branch = "mission/" + name

        def there():
            done = self.j.run(["git", "-C", self._path(project), "rev-list", "--count", "main.." + branch],
                              env=self.j.env)
            return int(done.stdout or 0) >= int(count) and self._rests(name)
        if not self.j.wait(there, 200, 1):
            raise RuntimeError("{} made no commit".format(name))

    def _rests(self, name):
        return any(one.get("name") == name and one.get("status") == "idle"
                   for one in self.j.claude_sessions())

    def opens(self, columns, rows, theme):
        """volee, in a terminal of its own: where to read it."""
        J.write_text(os.path.join(self.j.config_dir, "tui.json"),
                     json.dumps({"theme": theme, "background": "theme"}))
        pane = nomux.interface(self.j, cwd=self.j.home, cols=columns, rows=rows)
        self.j.tmux("set", "-g", "status", "off")
        self.j.tmux("set", "-sg", "escape-time", "0")
        self.j.tmux("resize-window", "-t", pane.window, "-x", str(columns), "-y", str(rows))
        socket = self.j.tmux("display-message", "-p", "#{socket_path}").stdout.strip()
        return {"socket": socket, "window": pane.window}

    def _volee(self, *words):
        done = self.j.volee(*words)
        if done.returncode != 0:
            raise RuntimeError("volee {}: {}".format(words[0], done.stdout + done.stderr))


def run(j):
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
