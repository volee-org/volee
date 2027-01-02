"""A real volee among agents that do not exist, for the pictures of the page "who is who".

    python3 docs/films/stills/who.py path/to/volee

One piece of work grows: a lead, one agent and its mission, a second agent, a coordinator. The daemon,
the git repository, the branches of the mission and the commits are real, and the daemon is asked what
`volee launch` asks it (`mission.seat`, then `records.put`). What is invented is what a Claude Code
would send (`journeys/fakeclaude.py`): no model is called, no account is read, and everything is in a
folder of its own, removed at the end.

It is driven by `who.mjs` as `flock.py` is by `birds.mjs`: it writes how to open the interface, as one
line of JSON, then does what each line it reads says (the functions of `Who` whose name does not begin
by `_`), and answers with one line of JSON.
"""
import http.client
import json
import os
import sqlite3
import sys
import threading
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "..", "journeys"))
import journey
import perfkit


class Who:
    def __init__(self, bench, work):
        self.bench, self.work, self.agents, self.calls = bench, work, {}, 0
        self.projects = {}
        self.shop = self.project("shop")

    def project(self, name):
        """One more project: a real repository, with one commit."""
        path = self.projects[name] = os.path.join(self.work.root, name)
        os.makedirs(path)
        self.work.git(path, "init", "-q", "-b", "main")
        journey.write_text(os.path.join(path, "README.md"), "# {}\n".format(name))
        self.work.git(path, "add", "-A")
        self.work.git(path, "commit", "-q", "-m", "Open " + name)
        return path

    def _send(self, name, event, **more):
        return self.bench.post(*self.agents[name].body(event, **more))

    def _tool(self, name, event, tool, given, call, **more):
        return self._send(name, event, tool_name=tool, tool_input=given, tool_use_id=call, **more)

    def _call(self):
        self.calls += 1
        return "toolu_{:024x}".format(self.calls)

    def _comes(self, name, cwd):
        agent = self.agents[name] = self.bench.claude.add(cwd, name)
        self.bench.post(*agent.start(), pid=agent.process.pid)
        return agent

    def lead(self, name, task):
        """The person starts a lead, in the main folder."""
        agent = self._comes(name, self.shop)
        self.bench.ask("records.put", {"id": agent.session, "kind": "lead", "name": name,
                                       "session_id": agent.session, "cwd": self.shop, "task": task})

    def worker(self, name, task, above="", mission="", project="shop"):
        """What `volee launch worker` does: the daemon gives the agent its place on the branch of its
        mission, it starts there, and volee is told its session. `above` is the lead whose session
        runs the command: the two calls say it as the command does (`parent`), and volee hangs the
        mission under that lead. They are made from here, so volee keeps the person as the one who
        asked: no picture shows those words."""
        home = self.projects[project]
        said = {"id": str(uuid.uuid4()), "kind": "worker", "name": name, "cwd": home, "task": task}
        if above:
            said["parent"] = self.agents[above].session
        if mission:
            said["mission"] = mission
        given = self.bench.ask("mission.seat", said)
        if "seat" not in given:
            raise RuntimeError("no place given to {}: {}".format(name, json.dumps(given)[:600]))
        seat = given["seat"]
        if seat["own"]:  # `claude -w` makes that one.
            self.work.git(home, "worktree", "add", "-q", "-b", "worktree-" + name, seat["folder"], seat["branch"])
        agent = self._comes(name, seat["folder"])
        self.bench.ask("records.put", dict(given, session_id=agent.session))
        return {"branch": seat["branch"], "own": seat["own"]}

    def mission(self, name, objective, above=""):
        """What `volee launch mission` records: a mission opened with its coordinator, in the main folder."""
        agent = self._comes(name, self.shop)
        said = {"id": agent.session, "kind": "mission", "name": name, "session_id": agent.session,
                "cwd": self.shop, "mission": name, "objective": objective, "task": objective, "trees": []}
        if above:
            said["parent"] = self.agents[above].session
        self.bench.ask("records.put", said)

    def alone(self, name):
        """A session the person started in a terminal, and gave no role."""
        cwd = os.path.join(self.work.root, name)
        self.work.git(self.shop, "worktree", "add", "-q", "-b", name, cwd)
        self._comes(name, cwd)

    def coordinator(self):
        """What the interface does after the yes to a coordinator, once the daemon turned the launch of
        the mission into the launch of its coordinator (`mission.grow`): it starts the session, and
        tells the daemon which one it is. The session is a played one here, as the others."""
        store = sqlite3.connect("file:{}?mode=ro".format(self.bench.database), uri=True)
        try:
            rows = store.execute("SELECT body FROM launch_records WHERE closed_at IS NULL").fetchall()
        finally:
            store.close()
        waits = [record for record in map(json.loads, (row[0] for row in rows))
                 if record.get("grew") and not record.get("session_id")]
        if len(waits) != 1:
            raise RuntimeError("{} missions wait for a coordinator".format(len(waits)))
        record = waits[0]
        agent = self._comes(record["name"], record["cwd"])
        self.bench.ask("records.put", dict(record, session_id=agent.session))
        return {"name": record["name"]}

    def commits(self, name, subject, file="notes.md"):
        cwd = self.agents[name].cwd
        with open(os.path.join(cwd, file), "a", encoding="utf-8") as out:
            out.write(subject + "\n")
        self.work.git(cwd, "add", "-A")
        self.work.git(cwd, "commit", "-q", "-m", subject)

    def works(self, name, prompt="Go on."):
        self._status(name, "busy")
        self._send(name, "UserPromptSubmit", prompt=prompt)

    def uses(self, name, tool, given):
        """It does something: the card says what."""
        call = self._call()
        self._tool(name, "PreToolUse", tool, json.loads(given), call)

    def rests(self, name, said="It is done."):
        self._status(name, "idle")
        self._send(name, "Stop", last_assistant_message=said, background_tasks=[])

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

    def wonders(self, name, question, *choices):
        """A question asked with the question tool: volee holds it until somebody answers."""
        given = {"questions": [{"question": question, "header": "Question", "multiSelect": False,
                                "options": [{"label": choice, "description": ""} for choice in choices]}]}
        threading.Thread(target=self._waits, args=(name, given, self._call()), daemon=True).start()

    def _waits(self, name, given, call):
        # The hook of the question tool is a command that asks the daemon at this address, and waits.
        event, body = self.agents[name].body("PreToolUse", tool_name="AskUserQuestion", tool_input=given, tool_use_id=call)
        link = http.client.HTTPConnection("127.0.0.1", self.bench.port, timeout=900)
        try:
            link.request("POST", "/decide/AskUserQuestion", body,
                         {"Authorization": "Bearer " + self.bench.token, "Content-Type": "application/json"})
            link.getresponse().read()
        except (OSError, http.client.HTTPException):
            pass  # The daemon ended before anybody answered.
        finally:
            link.close()

    def launches(self, name, helper, kind="Explore"):
        self._send(name, "SubagentStart", agent_id=helper, agent_type=kind)

    def lands(self, name, helper, kind="Explore"):
        self._send(name, "SubagentStop", agent_id=helper, agent_type=kind)

    def runs(self, name, task):
        """A command in the background."""
        given = {"command": task, "run_in_background": True}
        self._tool(name, "PostToolUse", "Bash", given, self._call(), tool_response={"backgroundTaskId": task})

    def breaks(self, name, task):
        """That command fails: Claude Code tells its agent, as a prompt."""
        told = "<task-notification><task-id>{}</task-id><status>failed</status></task-notification>"
        self._send(name, "UserPromptSubmit", prompt=told.format(task))

    def asked(self, method, params="{}"):
        """Anything else the daemon is asked, as the interface or the command line would."""
        return self.bench.ask(method, json.loads(params))

    def volee(self, *words):
        """A command of volee, typed by the person in the main folder."""
        return {"said": self.bench.run(self.bench.binary, *words, cwd=self.shop)}

    def _status(self, name, status):
        self.agents[name].busy = status == "busy"
        self.bench.claude.list()


def main():
    binary = os.path.abspath(sys.argv[1])
    # Only the person launches a first agent: this volee is told who is who, as in the journeys.
    journey.as_the_person()
    with perfkit.Work() as work, perfkit.Bench(binary, work) as bench:
        bench.start_daemon()
        who = Who(bench, work)
        print("@@" + json.dumps({"env": bench.env, "command": [binary], "shop": who.shop}), flush=True)
        for line in sys.stdin:
            verb, *words = json.loads(line)
            if verb.startswith("_"):
                raise ValueError(verb)
            print("@@" + json.dumps(getattr(who, verb)(*words) or {}), flush=True)


if __name__ == "__main__":
    main()
