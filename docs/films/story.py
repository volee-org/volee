"""A real volee and one agent that is played, for the story film.

    python3 docs/films/story.py path/to/volee

The film follows one work from the task that is given to the merge. The daemon, the interface, the
project, its branch, its commits and the merge are real. The agent is played: nothing is a model's
call, and what a Claude Code would send is sent from here (`journeys/fakeclaude.py`). Where volee
starts or resumes the agent, it runs the `claude` of this trial, a stand-in that only notes what it
was asked: the film then plays the session that a real Claude Code would have started.

It is driven by `story.mjs`, as `flock.py` is by `birds.mjs`: one line of JSON says how to open the
interface, then each line read is one thing to do, answered by a line that starts with `@@`.
"""
import http.client
import json
import os
import subprocess
import sys
import threading
import time
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "journeys"))
import journey
import perfkit

# The `claude` of the trial: it lists the sessions, and notes every other thing it is asked to do.
CLAUDE = """#!/bin/sh
case "$*" in
  *--version*) echo "2.1.358 (Claude Code)";;
  agents*) echo >> "{listing}.asked"; cat "{listing}";;
  *--bg*) for word in "$PWD" "$@"; do printf '%s\\037' "$word"; done >> "{asked}"; printf '\\n' >> "{asked}"
     # What Claude Code says of a session it started in the background: the film writes it once the
     # session it plays is there.
     tries=0
     while [ ! -s "{said}" ] && [ "$tries" -lt 150 ]; do /bin/sleep 0.1; tries=$((tries + 1)); done
     cat "{said}" && rm -f "{said}";;
  # The conversation of a session (`claude attach`): a played agent has none to show.
  *) exec /bin/sleep 600;;
esac
"""

PROJECT = {
    "README.md": "# shop\n\nA small shop: a cart, its prices and its page.\n\n    npm test\n",
    "package.json": json.dumps({"name": "shop", "type": "module", "scripts": {"test": "node --test"}}, indent=2) + "\n",
    "src/price.js": (
        "// What a line of the cart costs, in cents.\n"
        "export function lineTotal(line) {\n"
        "  return line.price * line.count;\n"
        "}\n"),
    "src/cart.js": (
        "import { lineTotal } from \"./price.js\";\n\n"
        "// The cart of one visitor: its lines and what they cost.\n"
        "export function total(cart) {\n"
        "  return cart.lines.reduce((sum, line) => sum + lineTotal(line), 0);\n"
        "}\n"),
    "src/page.js": (
        "import { total } from \"./cart.js\";\n\n"
        "// The page of the cart, as text.\n"
        "export function cartPage(cart) {\n"
        "  const lines = cart.lines.map((line) => `${line.count} x ${line.name}`);\n"
        "  return [...lines, `Total: ${total(cart) / 100}`].join(\"\\n\");\n"
        "}\n"),
    "test/cart.test.js": (
        "import assert from \"node:assert\";\n"
        "import { test } from \"node:test\";\n"
        "import { total } from \"../src/cart.js\";\n\n"
        "test(\"the total of two lines\", () => {\n"
        "  assert.equal(total({ lines: [{ price: 250, count: 2 }, { price: 100, count: 1 }] }), 600);\n"
        "});\n"),
}

# What the agent writes first, then what it writes after the remark: whole files.
FIRST = {
    "src/cart.js": (
        "import { lineTotal } from \"./price.js\";\n\n"
        "// The cart of one visitor: its lines and what they cost.\n"
        "export function total(cart) {\n"
        "  return cart.lines.reduce((sum, line) => sum + lineTotal(line), 0);\n"
        "}\n\n"
        "// A cart with nothing in it.\n"
        "export function isEmpty(cart) {\n"
        "  return cart.lines.length == 0;\n"
        "}\n"),
    "src/page.js": (
        "import { isEmpty, total } from \"./cart.js\";\n\n"
        "// The page of the cart, as text.\n"
        "export function cartPage(cart) {\n"
        "  if (isEmpty(cart)) return \"Your cart is empty.\";\n"
        "  const lines = cart.lines.map((line) => `${line.count} x ${line.name}`);\n"
        "  return [...lines, `Total: ${total(cart) / 100}`].join(\"\\n\");\n"
        "}\n"),
    "test/cart.test.js": PROJECT["test/cart.test.js"] + (
        "\ntest(\"a cart with no line is empty\", () => {\n"
        "  assert.equal(isEmpty({ lines: [] }), true);\n"
        "});\n"),
}
FIRST["test/cart.test.js"] = FIRST["test/cart.test.js"].replace(
    "import { total } from", "import { isEmpty, total } from")
SECOND = {
    "src/page.js": FIRST["src/page.js"].replace(
        "return \"Your cart is empty.\";", "return \"Your cart is empty. Back to the shop?\";"),
}


class Story:
    project, written = PROJECT, {"first": FIRST, "second": SECOND}

    def __init__(self, bench):
        self.bench, self.agent, self.calls = bench, None, 0
        self.shop = os.path.join(bench.env["HOME"], "code", "shop")
        for path, text in self.project.items():
            self._write(self.shop, path, text)
        self._git(self.shop, "init", "-q", "-b", "main")
        self._git(self.shop, "add", "-A")
        self._git(self.shop, "commit", "-q", "-m", "Open the shop")
        self.asked = os.path.join(bench.root, "claude-asked")
        self.said = os.path.join(bench.root, "claude-said")
        with open(os.path.join(bench.root, "bin", "claude"), "w") as file:
            file.write(CLAUDE.format(listing=bench.claude.listing, asked=self.asked, said=self.said))
        self.read = 0

    def _write(self, root, path, text):
        os.makedirs(os.path.dirname(os.path.join(root, path)), exist_ok=True)
        with open(os.path.join(root, path), "w") as file:
            file.write(text)

    def _git(self, cwd, *words):
        done = subprocess.run(["git", *words], env=self.bench.env, cwd=cwd, capture_output=True, text=True, check=False)
        if done.returncode != 0:
            raise RuntimeError("git {}: {}".format(words[0], done.stderr.strip()))
        return done.stdout.strip()

    def _send(self, event, **more):
        return self.bench.post(*self.agent.body(event, **more))

    def _call(self):
        self.calls += 1
        return "toolu_{:024x}".format(self.calls)

    def _status(self, busy):
        self.agent.busy = busy
        self.bench.claude.list()

    def _asked(self, patience=20.0):
        """What volee asked the `claude` of the trial to do since the last time: the folder it was run
        from, then its words."""
        until = time.time() + patience
        while time.time() < until:
            # A word may hold several lines: what is asked ends where its last word does.
            lines = open(self.asked).read().split("\x1f\n")[:-1] if os.path.exists(self.asked) else []
            if len(lines) > self.read:
                self.read += 1
                return lines[self.read - 1].split("\x1f")
            time.sleep(0.1)
        raise RuntimeError("volee asked nothing of claude")

    # What is done before the film

    def repository(self):
        """The project is one volee knows, as after the guided start."""
        done = subprocess.run([self.bench.binary, "repos", "add", self.shop], env=self.bench.env, cwd=self.shop, capture_output=True, text=True, check=False)
        if done.returncode != 0:
            raise RuntimeError("volee repos add: " + done.stderr.strip())
        # The two things volee asks once, answered as the person would: they are not the story.
        self.bench.run(self.bench.binary, "practice", "set", "propose")
        self.bench.run(self.bench.binary, "language", "English")
        return {"said": done.stdout.strip()}

    # What a Claude Code would do

    def started(self):
        """volee has run `claude --bg -w <name> ...`: the session it asked for starts, in the copy of
        the project that Claude Code would have made. Says what volee ran."""
        cwd, *words = self._asked()
        name = words[words.index("-w") + 1] if "-w" in words else words[words.index("--name") + 1]
        folder = os.path.join(self.shop, ".claude", "worktrees", name)
        made = not os.path.exists(folder)
        if made:  # `claude -w` makes it, when volee did not.
            self._git(self.shop, "worktree", "add", "-q", "-b", "worktree-" + name, folder)
        self.agent = self.bench.claude.add(folder, name)
        self.name = name
        self.agent.kind = "background"
        self.prompt = words[-1]
        self._says(name)
        self.bench.post(*self.agent.start(), pid=self.agent.process.pid)
        return {"ran": ["claude", *words[:-1]], "from": cwd, "prompt": self.prompt[:300], "folder": folder, "made": made,
                "branch": self._git(folder, "branch", "--show-current")}

    def _says(self, name):
        with open(self.said + ".new", "w") as file:
            file.write("backgrounded \u00b7 {} \u00b7 {}\n".format(self.agent.session[:8], name))
        os.replace(self.said + ".new", self.said)

    def _says_in_its_conversation(self, who, text):
        """One line of its transcript, as Claude Code writes them: volee reads there what was said."""
        line = {"type": who, "sessionId": self.agent.session, "cwd": self.agent.cwd, "uuid": str(uuid.uuid4()),
                "timestamp": time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime()),
                "message": {"role": who, "content": [{"type": "text", "text": text}]}}
        if who == "assistant":
            line["message"].update(model="claude-opus-5-6", usage={
                "input_tokens": 2, "cache_creation_input_tokens": 500, "cache_read_input_tokens": 21_000,
                "output_tokens": 300})
        with open(self.agent.transcript, "a") as file:
            file.write(json.dumps(line) + "\n")

    def works(self, prompt=""):
        self._status(True)
        self._says_in_its_conversation("user", prompt or self.prompt)
        self._send("UserPromptSubmit", prompt=prompt or self.prompt)

    def reads(self, path):
        given, call = {"file_path": os.path.join(self.agent.cwd, path)}, self._call()
        self._send("PreToolUse", tool_name="Read", tool_input=given, tool_use_id=call)
        self._send("PostToolUse", tool_name="Read", tool_input=given, tool_use_id=call,
                   tool_response={"type": "text", "file": {"content": "", "numLines": 1}})

    def edits(self, which, path):
        """It writes one file of its change, for real."""
        text = self.written[which][path]
        given, call = {"file_path": os.path.join(self.agent.cwd, path), "content": text}, self._call()
        self._send("PreToolUse", tool_name="Write", tool_input=given, tool_use_id=call)
        self._write(self.agent.cwd, path, text)
        self._send("PostToolUse", tool_name="Write", tool_input=given, tool_use_id=call, tool_response={"type": "update"})

    def asks(self, command):
        """It asks to run a command: the hook waits for the answer of the person, as with a real agent."""
        given, call = {"command": command, "description": "Run the tests of the shop"}, self._call()
        self._send("PreToolUse", tool_name="Bash", tool_input=given, tool_use_id=call)
        self.answer = None
        threading.Thread(target=self._holds, args=(given, call), daemon=True).start()

    def _holds(self, given, call):
        try:
            event, body = self.agent.body("PermissionRequest", tool_name="Bash", tool_input=given, tool_use_id=call)
            self.answer = perfkit.fakeclaude.post(self.bench.port, self.bench.token, event, body) or {}
        except (OSError, http.client.HTTPException):
            self.answer = {}

    def answered(self):
        """What volee answered to the hook, once the person chose."""
        until = time.time() + 30
        while self.answer is None and time.time() < until:
            time.sleep(0.1)
        return {"answer": self.answer}

    def ran(self, command):
        given, call = {"command": command}, self._call()
        self._send("PostToolUse", tool_name="Bash", tool_input=given, tool_use_id=call,
                   tool_response={"stdout": "# pass 2\n# fail 0\n", "stderr": "", "interrupted": False})

    def commits(self, message):
        self._git(self.agent.cwd, "add", "-A")
        self._git(self.agent.cwd, "commit", "-q", "-m", message)

    def rests(self, said):
        self._status(False)
        self._says_in_its_conversation("assistant", said)
        self._send("Stop", last_assistant_message=said, background_tasks=[])

    def leaves(self):
        """Claude Code stops a session that rests: its program ends, its conversation stays."""
        self.bench.claude.agents.remove(self.agent)
        self.bench.claude.list()
        self.agent.end()
        self._send("SessionEnd", reason="other")

    def resumed(self):
        """volee has run `claude --bg --resume <session> "<text>"`: the same session starts again with
        that text. Says what volee ran, and the text."""
        cwd, *words = self._asked()
        if "--resume" not in words or words[words.index("--resume") + 1] != self.agent.session:
            raise RuntimeError("volee did not resume the session: {}".format(words))
        self.agent.process = self.agent.program()
        self.bench.claude.agents.append(self.agent)
        self._status(True)
        self._says(self.agent.name)
        self.bench.post(*self.agent.body("SessionStart", source="resume", model="claude-opus-5-6"), pid=self.agent.process.pid)
        self._says_in_its_conversation("user", words[-1])
        self._send("UserPromptSubmit", prompt=words[-1])
        return {"ran": ["claude", *words[:-1]], "text": words[-1], "from": cwd}

    def log(self):
        """The commits of main, to see that the merge is real."""
        return {"main": self._git(self.shop, "log", "--oneline", "-6", "main").split("\n")}

    def done(self, said, action="1"):
        """It says its action is done, with the command its brief gives it, from its own folder."""
        ran = subprocess.run(
            [self.bench.binary, "done", said, "--action", "{}/{}".format(self.name, action)],
            env=dict(self.bench.env, CLAUDE_CODE_SESSION_ID=self.agent.session), cwd=self.agent.cwd,
            capture_output=True, text=True, check=False)
        return {"said": (ran.stdout + ran.stderr).replace(self.bench.root, "<trial>")}

    def volee(self, *words):
        """What volee answers to one of its commands, in this trial."""
        done = subprocess.run([self.bench.binary, *words], env=self.bench.env, cwd=self.bench.root,
                              capture_output=True, text=True, check=False)
        return {"said": (done.stdout + done.stderr).replace(self.bench.root, "<trial>")}

    def daemon(self):
        """The last lines of the daemon, when something does not come."""
        return {"log": open(os.path.join(self.bench.root, "daemon.log")).read()[-3000:]}


def main(played=Story):
    binary = os.path.abspath(sys.argv[1])
    journey.as_the_person()
    with perfkit.Work() as work, perfkit.Bench(binary, work) as bench:
        story = played(bench)
        bench.start_daemon()
        print("@@" + json.dumps({"env": bench.env, "command": [binary], "folder": bench.root}), flush=True)
        for line in sys.stdin:
            verb, *words = json.loads(line)
            if verb.startswith("_"):
                raise ValueError(verb)
            print("@@" + json.dumps(getattr(story, verb)(*words) or {}), flush=True)


if __name__ == "__main__":
    main()
