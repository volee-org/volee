"""A real volee among agents that do not exist, for the pictures of the birds.

    python3 docs/films/flock.py path/to/volee

`volee demo` shows most states of a bird, but each on another bird, and one that is blocked only in its
film. Here one agent goes through all of them, in its place. Its daemon, its git repository and its
commits are real; what is invented is what a Claude Code would send (`journeys/fakeclaude.py`). No
model is called, no account is read, and everything is in a folder of its own, removed at the end.

It is driven by `birds.mjs`: it writes how to open the interface, as one line of JSON, then does
what each line it reads says (the functions of `Flock` whose name does not begin by `_`), and answers
`ok`.
"""
import http.client
import json
import os
import sys
import threading

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "journeys"))
import journey
import perfkit


class Flock:
    def __init__(self, bench, work):
        self.bench, self.work, self.agents, self.calls = bench, work, {}, 0
        self.main = os.path.join(work.root, "shop")
        os.makedirs(self.main)
        work.git(self.main, "init", "-q", "-b", "main")
        work.git(self.main, "commit", "-q", "--allow-empty", "-m", "Open the shop")

    def _send(self, name, event, **more):
        return self.bench.post(*self.agents[name].body(event, **more))

    def _tool(self, name, event, tool, given, call, **more):
        return self._send(name, event, tool_name=tool, tool_input=given, tool_use_id=call, **more)

    def _call(self):
        self.calls += 1
        return "toolu_{:024x}".format(self.calls)

    def comes(self, name, place, mission="", above=""):
        """Somebody new, of whom nothing is known but that it is there."""
        cwd = self.main
        if place != "lead":
            cwd = os.path.join(self.work.root, name)
            self.work.git(self.main, "worktree", "add", "-q", "-b", name, cwd)
        agent = self.agents[name] = self.bench.claude.add(cwd, name)
        self.bench.post(*agent.start(), pid=agent.process.pid)
        if place != "own":
            more = {"mission": mission} if mission else {}
            if above:
                more["parent"] = self.agents[above].session
            self.bench.record(agent, place, **more)

    def commits(self, name, count="1"):
        for n in range(int(count)):
            self.work.git(self.agents[name].cwd, "commit", "-q", "--allow-empty", "-m", "Part {}".format(n))

    def works(self, name):
        self._status(name, "busy")
        self._send(name, "UserPromptSubmit", prompt="Go on.")

    def rests(self, name):
        self._status(name, "idle")
        self._send(name, "Stop", last_assistant_message="It is done.", background_tasks=[])

    def fails(self, name, error="server_error"):
        """Its turn is cut by an error. `rate_limit` is the limit of the quota: since 0.34.0 that agent did
        not fail, it waits, and nobody can do anything for it."""
        self._status(name, "idle")
        self._send(name, "StopFailure", error=error)

    def asks(self, name, command):
        """The hook waits for the answer of the person, as it does with a real agent."""
        given, call = {"command": command}, self._call()
        self._tool(name, "PreToolUse", "Bash", given, call)
        threading.Thread(target=self._holds, args=(name, given, call), daemon=True).start()

    def _holds(self, name, given, call):
        try:
            self._tool(name, "PermissionRequest", "Bash", given, call)
        except (OSError, http.client.HTTPException):
            pass  # The daemon ended before the person answered.

    def merged(self, name):
        self.work.git(self.main, "merge", "-q", "--no-ff", "-m", "Merge " + name, name)

    def closes(self, mission, *left):
        """Its goal is reached: its agents end, and leave the tree."""
        self.bench.ask("records.close_mission", {"name": mission, "summary": "Done.", "leaves": [
            self.agents[name].session for name in left]})
        for name in left:
            self._send(name, "SessionEnd", reason="other")
            self.bench.claude.leave(self.agents[name])

    def launches(self, name, helper):
        self._send(name, "SubagentStart", agent_id=helper, agent_type="Explore")

    def lands(self, name, helper):
        self._send(name, "SubagentStop", agent_id=helper, agent_type="Explore")

    def runs(self, name, task):
        """A command in the background."""
        given = {"command": task, "run_in_background": True}
        self._tool(name, "PostToolUse", "Bash", given, self._call(), tool_response={"backgroundTaskId": task})

    def breaks(self, name, task):
        """That command fails: Claude Code tells its agent, as a prompt."""
        told = "<task-notification><task-id>{}</task-id><status>failed</status></task-notification>"
        self._send(name, "UserPromptSubmit", prompt=told.format(task))

    def _status(self, name, status):
        self.agents[name].busy = status == "busy"
        self.bench.claude.list()


def main():
    binary = os.path.abspath(sys.argv[1])
    # Only the person launches a first agent: this volee is told who is who, as in the journeys.
    journey.as_the_person()
    with perfkit.Work() as work, perfkit.Bench(binary, work) as bench:
        bench.start_daemon()
        flock = Flock(bench, work)
        print("@@" + json.dumps({"env": bench.env, "command": [binary]}), flush=True)
        for line in sys.stdin:
            verb, *words = json.loads(line)
            if verb.startswith("_"):
                raise ValueError(verb)
            getattr(flock, verb)(*words)
            print("@@{}", flush=True)


main()
