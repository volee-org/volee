"""What several journeys do the same way: read the process table, `volee ls`, and fill
the dialog of `+`. Not a journey."""
import json
import re
import subprocess


def processes(word):
    """The full command lines of the processes that carry `word`."""
    listed = subprocess.run(["ps", "-axww", "-o", "pid=,command="], capture_output=True,
                            text=True, check=False).stdout
    return [line.strip() for line in listed.splitlines()
            if word in line and " ps " not in line and "grep" not in line]


def claude_line(word):
    """The command line of the `claude` process started with `--name word`, or None."""
    return next((p for p in processes("--name " + word)
                 if "/claude " in p and "--session-id" in p), None)


def session_id(line):
    found = re.search(r"--session-id (\S+)", line)
    return found.group(1).strip("'") if found else None


def listed(j):
    """`volee ls --json`: the agents volee lists, by name."""
    try:
        data = json.loads(j.volee("ls", "--json").stdout or "[]")
    except json.JSONDecodeError:
        return {}
    return {a.get("name"): a for a in data if isinstance(a, dict)}


def state(agent):
    """The state word of an agent of `volee ls --json`."""
    value = (agent or {}).get("state")
    if isinstance(value, dict):
        return str(value.get("state"))
    return str(value)


def to_field(ui, label):
    """Presses tab until the dialog's cursor is on the field `label`."""
    for _ in range(4):
        if ui.sees("▸ " + label, timeout=1.5):
            return True
        ui.keys("Tab")
    return ui.sees("▸ " + label, timeout=1.5)


def new_lead(j, ui, name, task, model_steps=2, worker_model_steps=3, worker_effort_steps=2):
    """Fills `+` as a lead in the directory volee runs in: haiku for itself (two steps
    right of sonnet), haiku and low for its workers. Returns after pressing Enter."""
    ui.keys("+")
    j.require("the dialog opens", ui.sees("● worker"))
    ui.keys("BTab", "BTab", "Right", "Right")
    j.require("it is a lead", ui.sees("● lead", "its workers"))
    j.require("the cursor can go to the name", to_field(ui, "name"))
    ui.type(name)
    j.require("then to the task", to_field(ui, "first task"))
    if task:
        ui.type(task)
    j.require("then to the model", to_field(ui, "model"))
    ui.keys(*["Right"] * model_steps)
    ui.keys("Tab", "Tab")  # Its effort is left; then its workers' model.
    ui.keys(*["Right"] * worker_model_steps)
    ui.keys("Tab", *["Right"] * worker_effort_steps)
