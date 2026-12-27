"""Trials, not a journey: which way of changing the model, the effort and the permission mode of an
agent keeps its session. Facts only: Claude Code's list, the transcripts, the hooks volee stored.

    TRIAL=options,rm,file,live,terminal python3 journeys/tune_proof.py --volee <binary>
"""
import glob
import json
import os
import sqlite3
import subprocess
import time

import journey as J
from common import listed, state

READY = "Remember the word heron. Reply with the single word ready."


class Trial:
    def __init__(self, j, repo):
        self.j, self.repo = j, repo

    def rows(self, session=None, name=None):
        return [s for s in self.j.claude_sessions(unfiltered=True)
                if (session is None or s.get("sessionId") == session)
                and (name is None or s.get("name") == name)]

    def claude(self, *args, cwd=None):
        t = time.time()
        done = self.j.run([self.j.claude_program, *args], cwd=cwd, env=self.j.env)
        self.j.say("$ claude {} -> {} in {:.1f}s\n    {}".format(
            " ".join(args)[:300].replace(self.j.workdir, "…"), done.returncode, time.time() - t,
            (done.stdout + done.stderr).strip()[:500].replace("\n", "\n    ")))
        return done

    def launch(self, label, task=READY, *more):
        j, name = self.j, self.j.prefix + "-" + label
        done = j.volee("launch", "worker", self.repo, name, task, "--model", "haiku",
                       "--effort", "low", *more)
        j.require(name + " is launched", done.returncode == 0, done.stdout + done.stderr)
        found = j.wait(lambda: listed(j).get(name), 90, 1)
        j.require("volee lists it", found)
        agent = J.Agent(j, name, found["session_id"], None)
        agent.cwd = found["cwd"]
        j.ids.append(agent.session_id)
        j._write_allowed()
        return agent

    def rest(self, agent, timeout=90):
        ok = self.j.wait(lambda: state(listed(self.j).get(agent.name)) in ("idle", "done")
                         and any(s.get("status") == "idle" for s in self.rows(agent.session_id)),
                         timeout, 1)
        self.j.check(agent.name + " rests", ok, listed(self.j).get(agent.name))

    def hooks(self, session):
        with sqlite3.connect("file:" + os.path.join(self.j.state_dir, "volee.db") + "?mode=ro",
                             uri=True) as db:
            return [(e, json.loads(p)) for e, p in db.execute(
                "select event, payload from hook_events where session_id = ? order by seq",
                (session,)).fetchall()]

    def facts(self, agent, title):
        """Everything known of it, now."""
        entries = agent.transcript()
        models = [(e.get("message") or {}).get("model") for e in entries
                  if e.get("type") == "assistant"]
        usage = [(e.get("message") or {}).get("usage") or {} for e in entries
                 if e.get("type") == "assistant"]
        last = usage[-1] if usage else {}
        hooks = self.hooks(agent.session_id)
        self.j.say("== {} · {}".format(title, agent.name))
        for row in self.rows(name=agent.name):
            self.j.say("   claude: " + json.dumps({k: row.get(k) for k in
                       ("sessionId", "id", "pid", "kind", "status", "state", "name")}))
        self.j.say("   entries {} · models {} · last usage in={} read={} write={}".format(
            len(entries), models, last.get("input_tokens"), last.get("cache_read_input_tokens"),
            last.get("cache_creation_input_tokens")))
        self.j.say("   modes in transcript {}".format(
            [e.get("permissionMode") for e in entries if e.get("permissionMode")]))
        self.j.say("   hooks " + str([(e, (p.get("effort") or {}).get("level"),
                                       p.get("permission_mode"), p.get("source") or p.get("reason"),
                                       p.get("model")) for e, p in hooks]))
        row = listed(self.j).get(agent.name) or {}
        self.j.say("   volee " + json.dumps({k: row.get(k) for k in (
            "session_id", "state", "mission", "role", "model", "effort", "permission_mode", "cwd",
            "parent")}))

    def tell(self, agent, text="Reply with only the word I asked you to remember."):
        done = self.j.volee("tell", agent.name, text, "--wait", "90")
        self.j.say("tell -> {} {}".format(done.returncode, (done.stdout + done.stderr)[:300]))
        time.sleep(3)

    def settings(self, agent):
        """The settings file volee gave it."""
        return glob.glob(os.path.join(self.j.state_dir, "briefs", agent.name + "-*.json"))[0]

    def job(self, agent):
        for path in glob.glob(os.path.join(self.j.claude_config, "jobs", agent.session_id[:8],
                                           "state.json")):
            data = json.loads(J.read_text(path))
            self.j.say("   job file: " + json.dumps(data)[:1800].replace(self.j.workdir, "…"))

    def write(self, path, **values):
        data = json.loads(J.read_text(path))
        data.update(values)
        J.write_text(path, json.dumps(data, indent=1))


def respawn(t):
    """File changed, then `claude respawn`; then the flags of the launch taken out of the way."""
    a = t.launch("respawn")
    t.rest(a)
    t.write(t.settings(a), **IN_FILE)
    t.claude("respawn", a.session_id[:8])
    time.sleep(8)
    t.tell(a)
    t.facts(a, "after file + respawn")
    t.job(a)


def noflag(t):
    """A session started with its three settings in its file only, never as options."""
    a = t.launch("seed")
    t.rest(a)
    path = os.path.join(t.j.workdir, "own.json")
    data = json.loads(J.read_text(t.settings(a)))
    data.update(model="haiku", effortLevel="low", permissions={"defaultMode": "manual"})
    J.write_text(path, json.dumps(data))
    name = t.j.prefix + "-noflag"
    done = t.claude("--bg", "--name", name, "--settings", path, "--", READY, cwd=a.cwd)
    row = t.j.wait(lambda: t.rows(name=name), 30, 1)[0]
    b = J.Agent(t.j, name, row["sessionId"], None)
    b.cwd = a.cwd
    t.j.ids.append(b.session_id)
    t.j._write_allowed()
    t.j.wait(lambda: any(e == "Stop" for e, _ in t.hooks(b.session_id)), 60, 1)
    time.sleep(3)
    t.facts(b, "noflag before")
    t.job(b)
    t.write(path, **IN_FILE)
    time.sleep(3)
    t.tell(b)
    t.facts(b, "noflag, file changed, not restarted")
    t.claude("stop", b.session_id[:8])
    time.sleep(6)
    t.claude("--bg", "--resume", b.session_id, cwd=b.cwd)
    time.sleep(8)
    t.tell(b)
    t.facts(b, "noflag after file + resume alone")
    t.job(b)


def turned(t, agent, before):
    """Waits for one more finished turn than `before`."""
    t.j.wait(lambda: sum(e == "Stop" for e, _ in t.hooks(agent.session_id)) > before, 60, 1)
    time.sleep(2)


def slash(t):
    """The model given as the first words of the resumed session, the rest by its file."""
    a = t.launch("slash")
    t.rest(a)
    path = t.settings(a)
    data = json.loads(J.read_text(path))
    data["env"]["CLAUDE_CODE_EFFORT_LEVEL"] = "high"
    data["permissions"] = {"defaultMode": "acceptEdits"}
    J.write_text(path, json.dumps(data, indent=1))
    t.claude("stop", a.session_id[:8])
    time.sleep(6)
    t.claude("--bg", "--resume", a.session_id, "--", "/model sonnet", cwd=a.cwd)
    time.sleep(8)
    t.facts(a, "after file + resume with /model as its first words")
    t.claude("logs", a.session_id[:8])
    t.tell(a)
    t.facts(a, "and a message")
    t.job(a)
    # Cut again and resumed alone: is the change kept?
    t.claude("stop", a.session_id[:8])
    time.sleep(6)
    t.claude("--bg", "--resume", a.session_id, "--", "Reply with the single word pear.", cwd=a.cwd)
    time.sleep(10)
    t.facts(a, "stopped and resumed alone after the change")


def rmhand(t):
    """A background session in a worktree Claude Code did not make: stop, rm, resume with options."""
    a = t.launch("host")
    t.rest(a)
    tree = os.path.join(t.j.workdir, "byhand")
    subprocess.run(["git", "-C", t.repo, "worktree", "add", "-q", "-b", "byhand", tree], check=True)
    J.write_claude_json(t.j.claude_config, [t.j.workdir, t.repo, tree])
    name, path = t.j.prefix + "-hand", t.settings(a)
    t.claude("--bg", "--name", name, "--model", "haiku", "--effort", "low", "--settings", path,
             "--", READY, cwd=tree)
    row = t.j.wait(lambda: t.rows(name=name), 30, 1)[0]
    b = J.Agent(t.j, name, row["sessionId"], None)
    b.cwd = tree
    t.j.ids.append(b.session_id)
    t.j._write_allowed()
    turned(t, b, 0)
    t.claude("stop", b.session_id[:8])
    time.sleep(6)
    t.claude("rm", b.session_id[:8])
    t.j.say("worktree still there: {}".format(os.path.isdir(tree)))
    t.claude("--bg", "--resume", b.session_id, "--name", name, "--settings", path, *NEW, "--",
             "Reply with only the word I asked you to remember.", cwd=tree)
    turned(t, b, 1)
    t.facts(b, "after rm + options, worktree made by hand")
    t.job(b)


def dialog(t):
    a = t.launch("dialog")
    t.rest(a)
    t.claude("stop", a.session_id[:8])
    time.sleep(6)
    t.claude("--bg", "--resume", a.session_id, "--", "/model sonnet", cwd=a.cwd)
    time.sleep(5)
    pane = t.j.window([t.j.claude_program, "attach", a.session_id[:8]], cwd=a.cwd, name="see")
    time.sleep(6)
    pane.show("the dialog of /model")


RECALL = "Reply with only the word I asked you to remember."


def brief(t, agent):
    return glob.glob(os.path.join(t.j.state_dir, "briefs", agent.name + "-*.md"))[0]


def adopt(t, agent, session, label="copy"):
    other = J.Agent(t.j, agent.name, session, None)
    other.cwd = agent.cwd
    t.j.ids.append(session)
    t.j._write_allowed()
    return other


def git(agent, *args):
    return subprocess.run(["git", "-C", agent.cwd, *args], capture_output=True, text=True).stdout.strip()


def byhand(t, label, task=READY, *more):
    """A background session in a worktree Claude Code did not make, with volee's hooks."""
    tree = os.path.join(t.j.workdir, "tree-" + label)
    subprocess.run(["git", "-C", t.repo, "worktree", "add", "-q", "-b", label, tree], check=True)
    known = json.loads(J.read_text(os.path.join(t.j.claude_config, ".claude.json")))["projects"]
    J.write_claude_json(t.j.claude_config, [*known, tree])
    name, path = t.j.prefix + "-" + label, os.path.join(t.j.workdir, label + ".json")
    J.write_text(path, J.read_text(t.j.hook_settings()))
    t.claude("--bg", "--name", name, "--model", "haiku", "--effort", "low", "--settings", path,
             *more, "--", task, cwd=tree)
    row = t.j.wait(lambda: t.rows(name=name), 30, 1)[0]
    b = J.Agent(t.j, name, row["sessionId"], None)
    b.cwd, b.settings = tree, path
    t.j.ids.append(b.session_id)
    t.j._write_allowed()
    return b


def again(t, b, *options, prompt=RECALL):
    """Stop, rm, resume with options."""
    began = time.time()
    t.claude("stop", b.session_id[:8])
    t.j.wait(lambda: not any(s.get("pid") for s in t.rows(b.session_id)), 20, 0.3)
    t.claude("rm", b.session_id[:8])
    done = t.claude("--bg", "--resume", b.session_id, "--name", b.name, "--settings", b.settings,
                    *options, *(["--", prompt] if prompt else []), cwd=b.cwd)
    t.j.wait(lambda: any(s.get("pid") for s in t.rows(b.session_id)), 20, 0.3)
    t.j.say("away for {:.1f}s".format(time.time() - began))
    return done


def copy(t):
    a = t.launch("copy")
    t.rest(a)
    J.write_text(os.path.join(a.cwd, "work.txt"), "work\n")
    git(a, "add", ".")
    git(a, "commit", "-qm", "work")
    t.claude("stop", a.session_id[:8])
    time.sleep(6)
    known = {s["sessionId"] for s in t.rows()}
    t.claude("--bg", "--resume", a.session_id, "--name", a.name, "--settings", t.settings(a),
             "--append-system-prompt-file", brief(t, a), *NEW, cwd=a.cwd)
    row = t.j.wait(lambda: [s for s in t.rows() if s["sessionId"] not in known], 20, 0.5)[0]
    b = adopt(t, a, row["sessionId"])
    t.j.say("transcript right after: old {} entries, copy {} entries".format(
        len(a.transcript()), len(b.transcript())))
    t.tell(b, RECALL)
    turned(t, b, 0)
    t.facts(b, "the copy")
    t.j.say("prompts in the copy {} · in the old {}".format(len(b.prompts()), len(a.prompts())))
    t.j.say("cwd {} branch {}".format(row.get("cwd"), git(a, "branch", "--show-current")))
    t.claude("rm", a.session_id[:8])
    # The way back: the copy is stopped, the first one goes on.
    t.claude("stop", b.session_id[:8])
    time.sleep(6)
    t.claude("--bg", "--resume", a.session_id, "--", RECALL, cwd=a.cwd)
    turned(t, a, 1)
    t.facts(a, "the old one again")


def refused(t):
    b = byhand(t, "refused")
    turned(t, b, 0)
    again(t, b, "--model", "nosuchmodel", "--effort", "low")
    time.sleep(8)
    t.facts(b, "with an unknown model")
    t.j.say("last entry: " + json.dumps(b.transcript()[-3:])[-900:])
    again(t, b, "--model", "haiku", "--effort", "low")
    turned(t, b, 1)
    t.facts(b, "put back")
    again(t, b, "--model", "haiku", "--permission-mode", "bypassPermissions")
    time.sleep(8)
    t.facts(b, "with bypassPermissions, not accepted on this account")


def effortenv(t):
    """What a program started by the agent inherits from the `env` of its settings."""
    b = byhand(t, "effortenv", "Use the Bash tool to run exactly this, once: "
               "printenv CLAUDE_CODE_EFFORT_LEVEL CLAUDE_EFFORT > effort.txt; env | grep -i effort "
               ">> effort.txt", "--allowedTools", "Bash")
    turned(t, b, 0)
    t.j.say("option low, child sees: " + repr(J.read_text(os.path.join(b.cwd, "effort.txt"))))
    data = json.loads(J.read_text(b.settings))
    data.setdefault("env", {})["CLAUDE_CODE_EFFORT_LEVEL"] = "high"
    J.write_text(b.settings, json.dumps(data))
    t.claude("stop", b.session_id[:8])
    time.sleep(6)
    t.claude("--bg", "--resume", b.session_id, "--", "Run exactly the same command again.", cwd=b.cwd)
    turned(t, b, 1)
    t.j.say("env high, child sees: " + repr(J.read_text(os.path.join(b.cwd, "effort.txt"))))
    # A session started from there with --effort low.
    env = dict(t.j.env, CLAUDE_CODE_EFFORT_LEVEL="high")
    done = t.j.run([t.j.claude_program, "-p", "--model", "haiku", "--effort", "low", "--settings",
                    t.j.hook_settings(), "Reply with the single word ready."], cwd=b.cwd, env=env)
    with sqlite3.connect("file:" + os.path.join(t.j.state_dir, "volee.db") + "?mode=ro", uri=True) as db:
        rows = db.execute("select session_id, payload from hook_events where event='Stop'").fetchall()
    t.j.say("child -p --effort low: {} · Stop efforts {}".format(done.stdout.strip()[:80], [
        (s[:8], (json.loads(p).get("effort") or {}).get("level")) for s, p in rows]))


def sleepers(t, word):
    out = subprocess.run(["ps", "-axo", "pid=,ppid=,command="], capture_output=True, text=True).stdout
    return [line.strip()[:120] for line in out.splitlines() if word in line and "ps -ax" not in line]


def programs(t):
    b = byhand(t, "programs", "Use the Bash tool with run_in_background true to run exactly: "
               "sleep 98761 . Then use the Agent tool, in the background, with this prompt: 'Run the "
               "Bash command: sleep 98762 , in the foreground, then say done.' Then reply ready.",
               "--allowedTools", "Bash,Agent")
    turned(t, b, 0)
    t.j.wait(lambda: sleepers(t, "sleep 98762"), 30, 1)
    t.j.say("programs before: {}".format(sleepers(t, "sleep 9876")))
    t.claude("stop", b.session_id[:8])
    time.sleep(2)
    t.j.say("after stop: {}".format(sleepers(t, "sleep 9876")))
    t.claude("rm", b.session_id[:8])
    t.claude("--bg", "--resume", b.session_id, "--name", b.name, "--settings", b.settings, *NEW,
             "--allowedTools", "Bash,Agent", cwd=b.cwd)
    time.sleep(12)
    t.j.say("after the resume: {}".format(sleepers(t, "sleep 9876")))
    t.facts(b, "after")
    t.j.say("last entries: " + json.dumps([e.get("message") or e.get("content") or e.get("type")
                                            for e in b.transcript()[-6:]])[:1800])


def pending(t):
    b = byhand(t, "pending", "Use the Bash tool to run exactly: touch asked.txt", "--permission-mode",
               "manual")
    t.j.wait(lambda: any(e == "PermissionRequest" for e, _ in t.hooks(b.session_id)), 40, 1)
    time.sleep(2)
    t.facts(b, "a permission waits")
    pane = t.j.window([t.j.claude_program, "attach", b.session_id[:8]], cwd=b.cwd, name="attached")
    time.sleep(5)
    told = subprocess.Popen([t.j.command, "tell", b.name, RECALL + " (kept message)"], env=t.j.env)
    told.wait(30)
    again(t, b, "--model", "sonnet", "--permission-mode", "manual", prompt=None)
    time.sleep(12)
    t.facts(b, "stopped while a permission waited, resumed with no first words")
    t.j.say("messages: " + t.j.volee("tell", "--list").stdout[:900])
    t.j.say("prompts: {}".format(b.prompts()[-3:]))
    pane.show("the terminal that was attached")


def midturn(t):
    b = byhand(t, "midturn", "Use the Bash tool to run exactly: sleep 40; echo over > over.txt",
               "--allowedTools", "Bash")
    t.j.wait(lambda: any(e == "PreToolUse" for e, _ in t.hooks(b.session_id)), 40, 1)
    time.sleep(3)
    again(t, b, *NEW, "--allowedTools", "Bash", prompt=None)
    time.sleep(12)
    t.facts(b, "stopped in the middle of a turn")
    t.j.say("over.txt there: {} · last entries: {}".format(
        os.path.exists(os.path.join(b.cwd, "over.txt")),
        json.dumps([e.get("message") or e.get("type") for e in b.transcript()[-5:]])[:1500]))


def tree_digest(folder):
    """Every file of a folder and its bytes, `.git` too, and what git says of it."""
    found = {}
    for root, _, files in os.walk(folder):
        for name in files:
            path = os.path.join(root, name)
            found[os.path.relpath(path, folder)] = J.digest(path)
    return found


def intact(t):
    """rm on a folder volee would have made, with everything one can lose in it."""
    b = byhand(t, "intact")
    turned(t, b, 0)
    J.write_text(os.path.join(b.cwd, ".gitignore"), "secret.env\nbuilt/\n")
    J.write_text(os.path.join(b.cwd, "work.txt"), "work\n")
    git(b, "add", ".")
    git(b, "commit", "-qm", "unpushed work")
    J.write_text(os.path.join(b.cwd, "work.txt"), "work changed\n")
    J.write_text(os.path.join(b.cwd, "staged.txt"), "staged\n")
    git(b, "add", "staged.txt")
    J.write_text(os.path.join(b.cwd, "untracked.txt"), "untracked\n")
    J.write_text(os.path.join(b.cwd, "secret.env"), "ignored\n")
    J.write_text(os.path.join(b.cwd, "built", "out.bin"), "ignored\n")
    for locked in (False, True):
        if locked:
            git(b, "worktree", "lock", b.cwd)
        seen = (tree_digest(b.cwd), git(b, "status", "--porcelain", "--ignored"), git(b, "rev-parse", "HEAD"),
                git(b, "branch", "--list"), git(b, "worktree", "list"))
        t.claude("stop", b.session_id[:8])
        t.j.wait(lambda: not any(s.get("pid") for s in t.rows(b.session_id)), 20, 0.3)
        t.claude("rm", b.session_id[:8])
        after = (tree_digest(b.cwd), git(b, "status", "--porcelain", "--ignored"), git(b, "rev-parse", "HEAD"),
                 git(b, "branch", "--list"), git(b, "worktree", "list"))
        t.j.check("all is as it was after rm, byte for byte (locked: {})".format(locked), seen == after,
                  "{} files · {}".format(len(seen[0]), seen[1].replace("\n", " | ")))
        # The resume then fails: the conversation goes on with the old options.
        done = t.claude("--bg", "--resume", b.session_id, "--name", b.name, "--settings", b.settings,
                        "--permission-mode", "bypassPermissions", cwd=b.cwd)
        t.j.check("the resume is refused", done.returncode != 0)
        turns = sum(e == "Stop" for e, _ in t.hooks(b.session_id))
        t.claude("--bg", "--resume", b.session_id, "--name", b.name, "--settings", b.settings, "--model",
                 "haiku", "--effort", "low", "--", RECALL, cwd=b.cwd)
        turned(t, b, turns)
        t.facts(b, "put back after a refused resume")


def cleanrm(t):
    """rm on a worker launched as volee does today, with nothing to lose."""
    a = t.launch("cleanrm")
    t.rest(a)
    t.claude("stop", a.session_id[:8])
    time.sleep(3)
    t.claude("rm", a.session_id[:8])
    t.j.say("folder there: {} · worktrees: {}".format(os.path.isdir(a.cwd), t.j.run(
        ["git", "-C", t.repo, "worktree", "list"]).stdout))
    t.claude("--bg", "--resume", a.session_id, *NEW, "--", RECALL, cwd=t.repo)
    time.sleep(6)
    t.facts(a, "resumed from the repository after its folder went")


def notrust(t):
    """A worktree made by hand at the place Claude Code uses, only the repository trusted."""
    J.write_text(os.path.join(t.repo, ".claude", "settings.local.json"),
                 json.dumps({"env": {"VJ_MARK": "from-the-main-checkout"}}))
    J.write_text(os.path.join(t.repo, "CLAUDE.local.md"), "The word of the day is plover.\n")
    for label, more in (("plain", []), ("dashw", ["-w", "dashw"])):
        tree = os.path.join(t.repo, ".claude", "worktrees", label)
        if not more:
            subprocess.run(["git", "-C", t.repo, "worktree", "add", "-q", "-b", label, tree], check=True)
        name = t.j.prefix + "-" + label
        t.claude("--bg", *more, "--name", name, "--model", "haiku", "--effort", "low", "--settings",
                 t.j.hook_settings(), "--allowedTools", "Bash", "--",
                 "Use the Bash tool to run exactly this, once: printenv VJ_MARK > mark.txt; git -C "
                 + t.repo + " status --short > outside.txt 2>&1", cwd=t.repo if more else tree)
        rows = t.j.wait(lambda: t.rows(name=name), 15, 1)
        t.j.say("{}: {}".format(label, rows))
        if rows:
            b = J.Agent(t.j, name, rows[0]["sessionId"], None)
            b.cwd = tree
            turned(t, b, 0)
            t.j.say("{} sees the settings of the main checkout: {!r} · calls {}".format(
                label, J.read_text(os.path.join(tree, "mark.txt")), json.dumps(b.tool_calls())[:900]))
            t.job(b)


def copy2(t):
    """The copy with its first words, and what is left of the first one."""
    a = t.launch("copy2")
    t.rest(a)
    t.claude("stop", a.session_id[:8])
    time.sleep(6)
    known = {s["sessionId"] for s in t.rows()}
    t.claude("--bg", "--resume", a.session_id, "--name", a.name, "--settings", t.settings(a),
             "--append-system-prompt-file", brief(t, a), *NEW, "--", RECALL, cwd=a.cwd)
    row = t.j.wait(lambda: [s for s in t.rows() if s["sessionId"] not in known], 20, 0.5)[0]
    b = adopt(t, a, row["sessionId"])
    turned(t, b, 0)
    t.facts(b, "the copy, with first words")
    t.facts(a, "the first one")
    said = [e.get("message", {}).get("content") for e in b.transcript() if e.get("type") in ("user", "assistant")]
    t.j.say("turns in the copy: " + json.dumps(said)[:700])
    t.job(b)
    listing = t.j.volee("ls", "--json").stdout
    t.j.say("volee lists: {}".format([(x["name"], x["session_id"][:8], x["mission"], x["state"])
                                       for x in json.loads(listing)]))


def attached(t):
    b = byhand(t, "attached")
    turned(t, b, 0)
    pane = t.j.window(["sh", "-c", "claude attach {}; echo ATTACH-ENDED $?; sleep 300".format(
        b.session_id[:8])], cwd=b.cwd, name="attached")
    time.sleep(5)
    pane.show("attached before")
    again(t, b, *NEW, prompt=None)
    time.sleep(4)
    pane.show("attached after")


def second(t):
    """A copy of a worker of today, then a second change on that copy: is it still a copy?"""
    a = t.launch("second")
    t.rest(a)
    t.claude("stop", a.session_id[:8])
    time.sleep(6)
    known = {s["sessionId"] for s in t.rows()}
    words = ["--name", a.name, "--settings", t.settings(a), "--append-system-prompt-file", brief(t, a),
             "--allowedTools", "Bash"]
    t.claude("--bg", "--resume", a.session_id, *words, *NEW, "--", "Use the Bash tool to run exactly: "
             "git -C " + t.repo + " status --short", cwd=a.cwd)
    row = t.j.wait(lambda: [s for s in t.rows() if s["sessionId"] not in known], 20, 0.5)[0]
    b = adopt(t, a, row["sessionId"])
    turned(t, b, 0)
    t.j.say("git outside the worktree, in the copy: " + json.dumps(b.tool_calls("Bash"))[:600])
    t.claude("stop", b.session_id[:8])
    t.j.wait(lambda: not any(s.get("pid") for s in t.rows(b.session_id)), 20, 0.3)
    t.claude("rm", b.session_id[:8])
    t.j.say("folder there: {}".format(os.path.isdir(a.cwd)))
    t.claude("--bg", "--resume", b.session_id, *words, "--model", "haiku", "--effort", "medium",
             "--permission-mode", "manual", "--", RECALL, cwd=a.cwd)
    turned(t, b, 1)
    t.facts(b, "second change")


def tab(t):
    """A session in a terminal: ended by a signal, resumed in the background, then in a terminal."""
    import signal
    import ours
    a = t.j.agent("tab", READY)
    t.j.wait(a.resting, 60, 1)
    pid = a.listed()["pid"]
    ours.send(ours.known(pid, t.j.workdir), signal.SIGTERM)
    t.j.wait(lambda: not any(s.get("pid") for s in t.rows(a.session_id)), 20, 0.3)
    t.claude("--bg", "--resume", a.session_id, "--name", a.name, "--settings", t.j.hook_settings(), *NEW,
             "--", RECALL, cwd=t.repo)
    turned(t, a, 1)
    t.facts(a, "a session of a terminal, resumed in the background with options")
    a.pane.show("its terminal")


def cleanrm8(t):
    a = t.launch("cleanrm8")
    t.rest(a)
    t.claude("stop", a.session_id[:8])
    time.sleep(12)
    t.claude("rm", a.session_id[:8])
    t.j.say("folder there: {}".format(os.path.isdir(a.cwd)))


def moved(t, label, *more, prompt=RECALL):
    """A worker of today, everything pushed to a remote of the run, then its copy."""
    a = t.launch(label)
    t.rest(a)
    bare = os.path.join(t.j.workdir, "remote.git")
    if not os.path.isdir(bare):
        subprocess.run(["git", "clone", "-q", "--bare", t.repo, bare], check=True)
        subprocess.run(["git", "-C", t.repo, "remote", "add", "origin", bare], check=True)
    git(a, "push", "-q", "-u", "origin", "HEAD")
    t.claude("stop", a.session_id[:8])
    time.sleep(7)
    known = {s["sessionId"] for s in t.rows()}
    t.claude("--bg", "--resume", a.session_id, "--name", a.name + "-copy", "--settings", t.settings(a),
             "--append-system-prompt-file", brief(t, a), "--allowedTools", "Bash", *more, "--model",
             "haiku", "--effort", "medium", "--", prompt, cwd=t.repo if more else a.cwd)
    row = t.j.wait(lambda: [s for s in t.rows() if s["sessionId"] not in known], 20, 0.5)[0]
    b = adopt(t, a, row["sessionId"])
    b.name = a.name + "-copy"
    turned(t, b, 0)
    return a, b


def folder(t, a, what):
    t.j.say(">> {}: folder {} · ignored file {} · uncommitted file {}".format(
        what, os.path.isdir(a.cwd), os.path.exists(os.path.join(a.cwd, "secret.env")),
        os.path.exists(os.path.join(a.cwd, "new.txt"))))


def ignored(t, a):
    path = subprocess.run(["git", "-C", a.cwd, "rev-parse", "--git-path", "info/exclude"],
                          capture_output=True, text=True).stdout.strip()
    J.write_text(os.path.join(a.cwd, path), "secret.env\n")
    J.write_text(os.path.join(a.cwd, "secret.env"), "only here\n")


def oldrm(t):
    """`claude rm` of the first session, pushed and clean, but for an ignored file."""
    a, b = moved(t, "oldrm")
    ignored(t, a)
    J.write_text(os.path.join(a.cwd, "new.txt"), "not committed\n")
    t.claude("rm", a.session_id[:8])
    folder(t, a, "the copy runs, a file is not committed")
    t.claude("stop", b.session_id[:8])
    time.sleep(7)
    t.claude("rm", a.session_id[:8])
    folder(t, a, "the copy is stopped, a file is not committed")
    os.remove(os.path.join(a.cwd, "new.txt"))
    git(a, "worktree", "lock", "--reason", "volee: an agent works here", a.cwd)
    t.j.say(git(a, "worktree", "list", "--porcelain")[-400:])
    t.claude("rm", a.session_id[:8])
    folder(t, a, "the copy is stopped, all is committed, locked by volee")
    if os.path.isdir(a.cwd):
        git(a, "worktree", "unlock", a.cwd)
        t.claude("rm", a.session_id[:8])
        folder(t, a, "the same, not locked")


def view(t, label, lock):
    a, b = moved(t, label)
    ignored(t, a)
    J.write_text(os.path.join(a.cwd, "new.txt"), "not committed\n")
    if lock:
        t.j.say("lock: " + subprocess.run(["git", "-C", t.repo, "worktree", "lock", "--reason",
                "volee: an agent works here", a.cwd], capture_output=True, text=True).stderr)
    pane = t.j.window([t.j.claude_program, "agents"], cwd=t.repo, name="agents")
    time.sleep(6)
    pane.show("the agents view")
    for _ in range(6):
        if any(line.lstrip().startswith("❯") and a.name in line and a.name + "-copy" not in line
               for line in pane.screen().splitlines()):
            break
        pane.keys("Down")
    pane.keys("C-x", pause=1)
    pane.show("ctrl+x once")
    pane.keys("C-x", pause=4)
    pane.show("ctrl+x twice")
    folder(t, a, "ctrl+x twice on the first session, the copy runs, locked: {}".format(lock))
    t.j.say("left: {}".format([(s["name"], s.get("pid")) for s in t.rows()]))


def ctrlx(t):
    view(t, "ctrlx", False)


def ctrlxlock(t):
    view(t, "ctrlxlock", True)


def dashw(t):
    """The copy, with `-w <folder>` given again: is the guard on git there?"""
    a, b = None, None
    name = t.j.prefix + "-dashw"
    a, b = moved(t, "dashw", "-w", name,
                 prompt="Use the Bash tool to run exactly: git -C " + t.repo + " status --short")
    t.j.say("calls: " + json.dumps(b.tool_calls("Bash"))[:900])
    t.facts(b, "copy with -w")
    t.job(b)


NEW = ["--model", "sonnet", "--effort", "high", "--permission-mode", "acceptEdits"]
IN_FILE = {"model": "sonnet", "effortLevel": "high", "permissions": {"defaultMode": "acceptEdits"}}


def options(t):
    a = t.launch("options")
    t.rest(a)
    file = t.settings(a)
    t.facts(a, "before")
    t.job(a)
    t.claude("stop", a.session_id[:8])
    time.sleep(6)
    t.claude("--bg", "--resume", a.session_id, "--name", a.name, "--settings", file, *NEW,
             cwd=a.cwd)
    time.sleep(8)
    t.facts(a, "after options")


def rm(t):
    a = t.launch("rm")
    t.rest(a)
    file = t.settings(a)
    J.write_text(os.path.join(a.cwd, "work.txt"), "work\n")
    subprocess.run(["git", "-C", a.cwd, "add", "."], check=True)
    subprocess.run(["git", "-C", a.cwd, "commit", "-qm", "work"], check=True)
    t.claude("stop", a.session_id[:8])
    time.sleep(6)
    t.claude("rm", a.session_id[:8])
    t.j.say("worktree still there: {}".format(os.path.isdir(a.cwd)))
    cwd = a.cwd if os.path.isdir(a.cwd) else t.repo
    t.claude("--bg", "--resume", a.session_id, "--name", a.name, "--settings", file, *NEW, cwd=cwd)
    time.sleep(8)
    t.tell(a)
    t.facts(a, "after rm + options")


def file(t):
    a = t.launch("file")
    t.rest(a)
    path = t.settings(a)
    t.write(path, **IN_FILE)
    t.claude("stop", a.session_id[:8])
    time.sleep(6)
    t.claude("--bg", "--resume", a.session_id, cwd=a.cwd)
    time.sleep(8)
    t.settings(a)
    t.tell(a)
    t.facts(a, "after file + resume alone")
    t.job(a)


def live(t):
    a = t.launch("live")
    t.rest(a)
    path = t.settings(a)
    t.write(path, **IN_FILE)
    time.sleep(4)
    t.tell(a)
    t.facts(a, "after file, never stopped")


def terminal(t):
    a = t.launch("terminal")
    t.rest(a)
    path = t.settings(a)
    t.claude("stop", a.session_id[:8])
    time.sleep(6)
    pane = t.j.window([t.j.claude_program, "--resume", a.session_id, "--name", a.name,
                       "--settings", path, *NEW], cwd=a.cwd, name="terminal")
    time.sleep(10)
    t.tell(a)
    t.facts(a, "after a terminal resume with options")
    pane.show("the terminal")


def run(j):
    repo = j.scratch_repository("alone")
    J.write_claude_json(j.claude_config, [j.workdir, repo])
    j.sandbox_path = repo
    j.volee("repos", "add", repo)
    j.require("the journey's daemon starts", j.start_daemon())
    t = Trial(j, repo)
    for name in os.environ.get("TRIAL", "options,rm,file,live,terminal").split(","):
        j.say("######## " + name)
        try:
            globals()[name](t)
        except J.Stop:
            raise
        except Exception as error:
            j.check(name + " ran", False, repr(error))


if __name__ == "__main__":
    J.main("tune-proof", run, description=__doc__)
