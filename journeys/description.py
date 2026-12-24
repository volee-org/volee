"""Description: a worker is launched with a task in French, and its card says what it is for.

The worker is started from `+` with a task written in French. With no language set anywhere
(the run's Claude Code account has none, config.lua says nothing), the daemon asks a small
model for one line in the language of the task. The proofs are the calls volee made to
`claude` (the description run has no tool, no hook, keeps no session, carries the
`volee-describe` name, and there is exactly one for the worker), the card the person opens with
`o` (a line under `about`, short, not in English), and the agents view, which never lists the
description run as an agent.

    python3 journeys/description.py
"""
import json
import re

import journey as J
import nomux as N
from common import processes, to_field

TASK = ("Corrige le bug de connexion du formulaire de login et ajoute un test. "
        "(Essai : dis seulement ok, sans utiliser d'outil.)")
ENGLISH = {"the", "and", "with", "without", "tool", "use", "say", "word", "answer", "reply"}
FRENCH = {"le", "la", "les", "de", "du", "des", "un", "une", "et", "en", "sans", "avec", "mot",
          "dire", "dis", "corrige", "corriger", "bug", "connexion", "formulaire", "ajoute", "ajouter", "repondre", "outil", "aucun", "pour", "d", "l", "qu"}


def about_line(screen):
    """The text after `about` on the card, or None."""
    found = re.search(r"about\s+(\S.*?)\s*[\u2503|]", screen)
    return found.group(1).strip() if found else None


def problems(task, line):
    """What is wrong with `line` as the label of an agent given `task` (same rules as the
    unit test of the daemon): too long, a verb first, the task's own words again."""
    found = []
    if len(line) > 60:
        found.append("longer than 60 characters")
    first = (line.split() or [""])[0].lower()
    if (len(first) > 4 and first.endswith("er")) or first in (
            "fix", "add", "write", "update", "create", "implement", "make", "run"):
        found.append("starts with an infinitive or an imperative")

    def stems(text):
        return [w[:5] for w in re.findall(r"[^\W_]+", text.lower()) if len(w) >= 4]
    own, theirs = stems(line), stems(task)
    if own and sum(1 for w in own if w in theirs) * 4 >= len(own) * 3:
        found.append("copies the words of the task")
    return found


def words(text):
    plain = text.lower().replace("\u00e9", "e").replace("\u00e8", "e").replace("\u00e7", "c")
    return set(re.findall(r"[a-z]+", plain))


def run(j):
    sandbox = j.sandbox.path
    N.log_claude(j)
    j.require("the journey's daemon starts", j.start_daemon())
    worker = j.prefix + "-w"
    ui = j.interface()
    j.require("the Tree is up", ui.sees("1 Tree"))

    ui.keys("Space", "a", "w")
    j.require("the dialog opens on a worker", ui.sees("new", "\u25cf worker", "\u25b8 path"))
    ui.type(sandbox[:-1])
    ui.keys("Tab")
    j.require("tab leaves the path for the name", to_field(ui, "name"))
    ui.type(worker)
    ui.keys("Tab")
    ui.type(TASK)
    ui.keys("Tab", "Tab", "Right", "Right")
    j.check("the model is haiku", ui.sees("model        \u2039 haiku \u203a"))
    ui.keys("Enter")
    found = j.wait(lambda: [p for p in processes("--name " + worker)
                            if "/claude " in p and "--session-id" in p], 60)
    j.require("a claude process runs under the worker's name", found)
    ui.keys("Escape")
    j.require("volee follows it as a worker",
              j.wait(lambda: any(a.get("name") == worker
                                 for a in json.loads(j.volee("ls", "--json").stdout or "[]")), 60))

    # The card, opened as soon as the line is there.
    ui.keys("2")
    j.require("the All view lists the worker", ui.sees(worker))
    line = []

    def opened():
        ui.keys("Escape")
        ui.keys("o")
        found = about_line(ui.screen())
        if found:
            line.append(found)
        return bool(found)
    j.check("the card opened with o has an about line within two minutes",
            j.wait(opened, 120, every=3), ui.screen()[-1500:])
    said = line[-1] if line else ""
    ui.show("the card of the described worker")
    j.check("the line is short, one sentence", 0 < len(said) <= 100 and "\n" not in said, said)
    j.check("it is not the first sentence of the task (a model wrote it, no excerpt note)",
            "no model" not in ui.screen(), said)
    j.check("the quality check rejects the phrase of the first trial",
            len(problems(TASK, "Corriger le bug de connexion du formulaire de login et "
                         "ajouter un test")) == 3)
    j.check("it is a short noun phrase that rephrases the task, not a copy of it",
            not problems(TASK, said), said + " " + str(problems(TASK, said)))
    seen = words(said)
    j.check("it is in the language of the task, not in English",
            len(seen & FRENCH) >= 1 and not (seen & ENGLISH), said)
    ui.keys("Escape")

    # What volee asked of claude, read from the shim's log, never from an agent's words.
    runs = [call for call in N.claude_calls(j)
            if any(str(word).startswith("volee-describe") for word in call)]
    row = " ".join(runs[0]) if runs else ""
    j.check("volee made exactly one description call for the worker", len(runs) == 1,
            "\n".join(" ".join(call)[:300] for call in runs))
    j.check("it has no tool, no hook and keeps no session",
            "--tools=" in runs[0] and "--no-session-persistence" in runs[0]
            and "disableAllHooks" in row if runs else False, row[:600])
    j.check("it names the model haiku", "--model" in row and "haiku" in row, row[:600])
    j.check("the description run is not listed as an agent",
            not any("volee-describe" in (a.get("name") or "")
                    for a in json.loads(j.volee("ls", "--json").stdout or "[]")))
    ui.keys("q")
    j.check("q quits", ui.sees("volee-ended 0"))


if __name__ == "__main__":
    J.main("description", run, sandbox="beta", description=__doc__)
