"""Legacy http hooks beside command hooks: what a person who updates volee has.

A project's `.claude/settings.local.json` still holds the `http` entries of this daemon, written
by an earlier `volee doctor --project`, and the account (here `--settings`) now holds the command
hooks. Two real haiku sessions of the sandbox:

  1. both kinds of hook at once: how many events arrive, and whether a permission allowed
     in volee lets the session go on at once;
  2. after `volee agents setup` migrated the project's earlier entries: each event
     arrives once, the permission is asked once, and the session goes on at once.

Nothing here writes ~/.claude/settings.json: `Guard` checks its digest.

    python3 journeys/legacy_hooks.py
"""
import json
import os
import time

import command_hooks as C
import common
import journey as J

TOUCH = ("Use the Bash tool to run exactly this command, once: touch trials/{} . "
         "Do nothing else, whatever the result.")


def legacy_settings(j):
    """The `http` entries `volee doctor --project` wrote before command hooks."""
    token = (J.read_text(os.path.join(j.state_dir, "hook-token")) or "").strip()
    hooks = {}
    for event in C.EVENTS:
        timeout = C.PERMISSION_TIMEOUT if event == "PermissionRequest" else 5
        hooks[event] = [{"hooks": [{"type": "http", "timeout": timeout,
                                    "url": "http://127.0.0.1:{}/hooks/{}".format(j.port, event),
                                    "headers": {"Authorization": "Bearer " + token}}]}]
    return {"hooks": hooks}


def trial(j, label, settings):
    """A permission with both kinds of hook: returns the facts."""
    name = "{}-{}.txt".format(j.prefix, label)
    path = os.path.join(j.sandbox.trials, name)
    agent = j.agent(label, TOUCH.format(name), hooks=False, extra=("--settings", settings))
    # volee opens on the most urgent agent: the interface comes after the session.
    ui = j.interface()
    # An agent of an earlier trial may still be alive: Messages goes to this request.
    shown = common.request(ui, "touch trials/" + name, "1 Allow")
    if not shown:
        j.say("DEBUG events: {}".format([e.get("event") for e in j.events(agent.session_id)]))
        j.say("DEBUG agent screen:\n" + agent.pane.screen()[-1500:])
    j.require("the permission shows in Messages: " + label, shown, ui.screen())
    cards = common.waiting(ui)
    asked = [e for e in j.events(agent.session_id) if e.get("event") == "PermissionRequest"]
    j.require("Allow is chosen, then sent: " + label, common.answer(ui, "1"), ui.screen())
    left = time.time()
    # A second card for the same request would be asked now.
    asked_again = not common.nobody_waits(ui)
    common.back(ui)
    ui.keys("q")
    ran = j.wait(lambda: os.path.exists(path), 60, 0.2)
    seconds = time.time() - left
    j.wait(agent.resting, 60, 1)
    time.sleep(2)
    kinds = [e.get("event") for e in j.events(agent.session_id)]
    return {"cards": cards, "asked_again": asked_again,
            "permission_events_before_the_answer": len(asked), "ran": bool(ran),
            "seconds_to_run": round(seconds, 1), "PreToolUse": kinds.count("PreToolUse"),
            "UserPromptSubmit": kinds.count("UserPromptSubmit"),
            "PermissionRequest": kinds.count("PermissionRequest"),
            "calls": len(agent.tool_calls("Bash")), "agent": agent}


def run(j):
    os.makedirs(j.sandbox.trials, exist_ok=True)
    j.require("the journey's daemon starts", j.start_daemon())
    j.require("the sandbox has no project settings file to begin with",
              j.sandbox.hooks_before is None and not os.path.exists(j.sandbox.hooks_file))
    settings = C.write_settings(j, "command-hooks.json")

    # 1. Both kinds of hook.
    J.write_text(j.sandbox.hooks_file, json.dumps(legacy_settings(j), indent=2) + "\n")
    both = trial(j, "both", settings)
    j.say("MEASURE both kinds: " + json.dumps({k: v for k, v in both.items() if k != "agent"}))
    j.check("both kinds: the permission was decided in volee and the command ran at once",
            both["ran"] and both["seconds_to_run"] < 10, both["seconds_to_run"])
    # The reason for the migration: http and command are two handlers, Claude Code runs both.
    j.check("both kinds: each event arrives twice, as two handlers (the daemon holds one card)",
            both["PreToolUse"] == 2 * both["calls"] and both["UserPromptSubmit"] == 2
            and both["PermissionRequest"] == 2 * both["calls"],
            {k: v for k, v in both.items() if k != "agent"})
    j.check("both kinds: it is asked once", both["cards"] == 1 and not both["asked_again"],
            {k: both[k] for k in ("cards", "asked_again")})

    # 2. The account's `agents setup` (the journey's own home, never the person's) migrates
    # the earlier entries of the repositories volee knows.
    # The account's file is the run's own: the harness gives volee a Claude Code directory
    # of its own, whatever a command is run with.
    account = os.path.join(j.claude_config, "settings.json")
    j.require("the account file of the run is the one that is written",
              not os.path.exists(account))
    j.volee("repos", "add", j.sandbox.path)
    status = j.volee("agents", "status", "--agent", "claude")
    j.say(status.stdout)
    j.check("status says the project holds earlier entries volee no longer writes",
            "earlier hooks" in status.stdout and "entries volee no longer writes" in status.stdout,
            status.stdout[-200:])
    done = j.volee("agents", "setup", "--agent", "claude")
    j.say(done.stdout)
    after = J.read_text(j.sandbox.hooks_file)
    j.check("agents setup migrated them, said line by line, and left the file in place",
            done.returncode == 0 and "migrated " in done.stdout
            and after is not None and "127.0.0.1" not in after, done.stderr[:200])
    j.check("and wrote the account's file of the journey's home, not the person's",
            os.path.exists(account))
    again = trial(j, "migrated", settings)
    j.say("MEASURE migrated: " + json.dumps({k: v for k, v in again.items() if k != "agent"}))
    j.check("migrated: the command ran as soon as the answer left",
            again["ran"] and again["seconds_to_run"] < 10, again["seconds_to_run"])
    j.check("migrated: each event arrives once",
            again["PreToolUse"] == again["calls"] and again["UserPromptSubmit"] == 1
            and again["PermissionRequest"] == again["calls"],
            {k: v for k, v in again.items() if k != "agent"})


if __name__ == "__main__":
    J.main("legacy-hooks", run, sandbox="gamma", description=__doc__)
