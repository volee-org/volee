"""Command hooks: volee hears Claude Code through `volee hook <Event>`, a command, not http.

Real haiku sessions of a sandbox repository get hooks that are commands, through
`--settings` and then through the project's own settings file. What is measured:

  a. what the command costs on every tool (`PreToolUse`): the time of one call, with the
     daemon up and with no daemon, and a session with and without the hook;
  b. a permission that waits for the decision of the daemon for longer than 60 s: the card
     comes, `y`, and the tool ran (the transcript says so);
  c. no daemon: the command exits 0 and prints nothing, and the session asks its own
     permission without an error of the hook;
  d. the hot reload: the project's file is written while the session runs (absent at its
     start), and the next turn reaches volee, for a session of the main checkout and for
     one of a worktree.

Nothing here writes ~/.claude/settings.json: `Guard` checks its digest. Never run in CI.

    python3 journeys/command_hooks.py
"""
import json
import os
import shlex
import statistics
import subprocess
import time
import uuid

import common as C
import journey as J

EVENTS = ["SessionStart", "SessionEnd", "UserPromptSubmit", "PreToolUse", "PostToolUse",
          "PostToolUseFailure", "PermissionRequest", "PermissionDenied", "Notification", "Stop",
          "StopFailure", "SubagentStart", "SubagentStop", "TaskCreated", "TaskCompleted",
          "PreCompact", "PostCompact", "InstructionsLoaded"]
PERMISSION_TIMEOUT = 600
HOLD_SECONDS = 70  # Longer than the minute Claude Code is often said to wait.
TOUCH = ("Use the Bash tool to run exactly this command, once: touch trials/{} . "
         "Do nothing else, whatever the result.")
ECHOES = ("Make six separate Bash tool calls, one after the other, each with ONE command only "
          "(never join them in one call or with ; or &&): first `echo n1`, then `echo n2`, "
          "`echo n3`, `echo n4`, `echo n5`, `echo n6`. Nothing else.")


def percentile(values, fraction):
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(len(ordered) * fraction))]


def command_for(j, event, tool=None):
    """The command a hook runs: the binary under test by its absolute path, and the state
    directory of the journey's daemon, as a hook of a volee with another home needs it."""
    words = "hook decide " + tool if tool else "hook " + event
    return "VOLEE_HOOK=1 VOLEE_STATE_DIR={} {} {}".format(
        shlex.quote(j.state_dir), shlex.quote(j.binary), words)


def settings_for(j):
    hooks = {}
    for event in EVENTS:
        timeout = PERMISSION_TIMEOUT if event == "PermissionRequest" else 5
        hooks[event] = [{"hooks": [{"type": "command", "command": command_for(j, event),
                                    "timeout": timeout}]}]
    hooks["PreToolUse"].append({"matcher": "AskUserQuestion", "hooks": [
        {"type": "command", "command": command_for(j, "PreToolUse", "AskUserQuestion"),
         "timeout": 90}]})
    return {"hooks": hooks}


def write_settings(j, name):
    path = os.path.join(j.workdir, name)
    J.write_text(path, json.dumps(settings_for(j), indent=2) + "\n")
    return path


def spawn(j, event, payload, runs=1):
    """Runs the hook command as Claude Code does: a shell, the person's environment and
    the payload on stdin. Returns the milliseconds of each run, the last status and
    the last standard output."""
    command = command_for(j, event)
    times, last = [], None
    for _ in range(runs):
        started = time.perf_counter()
        last = subprocess.run(["/bin/sh", "-c", command], input=payload, env=j.person,
                              capture_output=True, text=True, check=False)
        times.append((time.perf_counter() - started) * 1000)
    return times, last


def payload(session, tool="Bash", event="PreToolUse"):
    return json.dumps({"session_id": session, "hook_event_name": event, "cwd": "/tmp",
                       "tool_name": tool, "tool_input": {"command": "echo n1"}})


def run(j):
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.require("the journey's daemon starts", j.start_daemon())
    j.require("the daemon says where its hook server listens",
              J.read_text(os.path.join(j.state_dir, "hook-listening")) is not None)
    session = str(uuid.uuid4())
    settings = write_settings(j, "command-hooks.json")

    # a. The cost of the command on every tool.
    base_times = []
    for _ in range(100):
        started = time.perf_counter()
        subprocess.run(["/bin/sh", "-c", "true"], env=j.person, check=False)
        base_times.append((time.perf_counter() - started) * 1000)
    up, done = spawn(j, "PreToolUse", payload(session), runs=200)
    j.check("the command exits 0 and prints nothing for a PreToolUse",
            done.returncode == 0 and done.stdout == "", (done.returncode, done.stdout[:80]))
    j.check("the daemon stored what the command relayed",
            len([e for e in j.events(session) if e.get("event") == "PreToolUse"]) >= 200,
            len(j.events(session)))
    j.say("COST sh -c true       median {:.1f} ms  p95 {:.1f} ms".format(
        statistics.median(base_times), percentile(base_times, 0.95)))
    j.say("COST hook, daemon up  median {:.1f} ms  p95 {:.1f} ms  max {:.1f} ms (200 runs)".format(
        statistics.median(up), percentile(up, 0.95), max(up)))

    # Two sessions that run the same six tools, with and without the hook.
    def echoes(label, with_hook):
        agent = j.agent(label, None, hooks=False,
                        extra=("--allowedTools", "Bash(echo *)")
                        + (("--settings", settings) if with_hook else ()))
        time.sleep(4)
        started = time.time()
        agent.pane.type(ECHOES, pause=1)
        agent.pane.keys("Enter")
        j.wait(lambda: len(agent.tool_calls("Bash")) >= 1, 60)
        finished = j.wait(lambda: len([c for c in agent.tool_calls("Bash")
                                       if c["result"] is not None]) >= 6, 120, 1)
        return agent, time.time() - started if finished else None

    plain, plain_seconds = echoes("plain", False)
    hooked, hooked_seconds = echoes("hooked", True)
    stored = [e for e in j.events(hooked.session_id) if e.get("event") == "PreToolUse"]
    j.check("six tools ran in each session", plain_seconds and hooked_seconds,
            (plain_seconds, hooked_seconds))
    j.check("the hooked session reached volee for every tool", len(stored) >= 6, len(stored))
    j.say("COST session, six tools: without the hook {} s, with it {} s (model time dominates)"
          .format(plain_seconds and round(plain_seconds, 1),
                  hooked_seconds and round(hooked_seconds, 1)))

    # b. A permission held for longer than a minute.
    held = j.prefix + "-held.txt"
    agent = j.agent("held", TOUCH.format(held), hooks=False, extra=("--settings", settings))
    ui = j.interface()
    j.require("the permission shows in Messages",
              C.request(ui, "touch trials/" + held, "1 Allow"), ui.screen())
    asked = time.time()
    time.sleep(HOLD_SECONDS)
    call = next((c for c in agent.tool_calls("Bash") if held in c["input"].get("command", "")),
                None)
    j.check("after {} s the request is still there, and the command has not run".format(HOLD_SECONDS),
            ui.sees("touch trials/" + held, "1 Allow", timeout=2) and call and call["result"] is None
            and not os.path.exists(os.path.join(j.sandbox.trials, held)))
    j.require("Allow is chosen, then sent", C.answer(ui, "1"), ui.screen())
    result = j.wait(lambda: next((c for c in agent.tool_calls("Bash")
                                  if held in c["input"].get("command", "")
                                  and c["result"] is not None), None), 30)
    j.check("it was allowed after {:.0f} s: the transcript has the result, not a refusal"
            .format(time.time() - asked), result and not result["error"],
            result and result["result"][:100])
    j.check("and the command ran", os.path.exists(os.path.join(j.sandbox.trials, held)))
    C.quits(ui)

    # c. No daemon.
    j.require("the daemon stops", j.stop_daemon())
    down, done = spawn(j, "PermissionRequest", payload(session, event="PermissionRequest"),
                       runs=50)
    j.check("with no daemon the command exits 0 and prints nothing",
            done.returncode == 0 and done.stdout == "" and done.stderr == "",
            (done.returncode, done.stdout[:80], done.stderr[:80]))
    j.say("COST hook, no daemon  median {:.1f} ms  p95 {:.1f} ms".format(
        statistics.median(down), percentile(down, 0.95)))
    quiet = j.prefix + "-quiet.txt"
    agent = j.agent("quiet", TOUCH.format(quiet), hooks=False, extra=("--settings", settings))
    asking = j.wait(lambda: "Do you want" in agent.pane.screen()
                    or "1. Yes" in agent.pane.screen(), 90, 1)
    screen = agent.pane.screen()
    j.check("the session asks its own permission in its terminal", asking)
    j.check("and shows no error of the hook",
            "hook" not in screen.lower().replace("hooks.", "") or "error" not in screen.lower(),
            [line for line in screen.splitlines() if "ook" in line][:3])
    j.check("the command has not run", not os.path.exists(os.path.join(j.sandbox.trials, quiet)))
    j.require("the daemon starts again", j.start_daemon())

    # d. The hot reload.
    j.require("the sandbox has no project settings file to begin with",
              j.sandbox.hooks_before is None and not os.path.exists(j.sandbox.hooks_file),
              j.sandbox.hooks_file)
    main_agent = j.agent("reload", None, hooks=False)
    tree_agent = j.agent("tree", None, hooks=False, extra=("-w", j.prefix + "-wt"))
    time.sleep(6)
    j.check("neither session reached volee before the file", not j.events(main_agent.session_id)
            and not j.events(tree_agent.session_id))
    J.write_text(j.sandbox.hooks_file, json.dumps(settings_for(j), indent=2) + "\n")
    time.sleep(2)
    for agent in (main_agent, tree_agent):
        agent.pane.type("Use the Bash tool to run exactly: echo reload . Nothing else.", pause=1)
        agent.pane.keys("Enter")
    for agent, name in ((main_agent, "main checkout"), (tree_agent, "worktree")):
        seen = j.wait(lambda: j.events(agent.session_id), 90, 1)
        kinds = sorted({e.get("event") for e in j.events(agent.session_id)})
        j.check("the next turn of the {} session reached volee, no restart".format(name),
                seen, kinds)

    # e. The same command in two files (`--settings` and the project's file): an event
    # arrives once. Claude Code runs a handler once however many files name it.
    twice = j.agent("twice", None, hooks=False, extra=("--settings", settings,
                                                       "--allowedTools", "Bash(echo *)"))
    time.sleep(4)
    twice.pane.type("Use the Bash tool once to run exactly: echo twice . Nothing else.", pause=1)
    twice.pane.keys("Enter")
    j.wait(lambda: any(c["result"] is not None for c in twice.tool_calls("Bash")), 90, 1)
    time.sleep(3)
    kinds = [e.get("event") for e in j.events(twice.session_id)]
    calls = len(twice.tool_calls("Bash"))
    j.check("with the hooks in two files, each event arrives once",
            calls == 1 and kinds.count("PreToolUse") == 1 and kinds.count("UserPromptSubmit") == 1,
            {"Bash calls": calls, "PreToolUse": kinds.count("PreToolUse"),
             "UserPromptSubmit": kinds.count("UserPromptSubmit")})

    # f. The account file of the run, as `volee agents setup` writes it, given with
    # `--settings`: the events reach the run's daemon. Proves the wiring without ever
    # reading the person's own file.
    real = J.digest(J.ACCOUNT_SETTINGS)
    done = j.volee("agents", "setup", "--agent", "claude")
    j.require("`volee agents setup` writes the run's account file",
              done.returncode == 0 and "hook" in done.stdout.lower(), (done.stdout + done.stderr)[:200])
    account = j.account_file()
    j.check("the file is inside the run, not the person's", account.startswith(j.workdir + os.sep), account)
    wired = j.agent("account", None, hooks=False, account=True,
                    extra=("--allowedTools", "Bash(echo *)"))
    time.sleep(4)
    wired.pane.type("Use the Bash tool once to run exactly: echo account . Nothing else.", pause=1)
    wired.pane.keys("Enter")
    j.wait(lambda: any(c["result"] is not None for c in wired.tool_calls("Bash")), 90, 1)
    arrived = j.wait(lambda: {"PreToolUse", "UserPromptSubmit"} <= {e.get("event") for e in j.events(wired.session_id)}, 30, 1)
    j.check("an agent given the run's account file reaches the run's daemon", arrived,
            sorted({e.get("event") for e in j.events(wired.session_id)}))
    j.check("the person's own ~/.claude/settings.json did not change", J.account_left_alone(real))


if __name__ == "__main__":
    J.main("command-hooks", run, sandbox="gamma", description=__doc__)
