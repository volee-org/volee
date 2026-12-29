"""A lead that has grown heavy gets a fresh conversation, and one key goes back (ADR 0080).

With no multiplexer, the person starts a lead in the background (haiku) and, as that lead, a
mission with one worker that waits for a file before it commits. The daemon of the run calls a
conversation heavy from a thousand tokens (`VOLEE_FRESH_HEAVY_TOKENS`), so that the lead is
heavy at once. First the refusals a person meets most: with no note newer than the person's last
word the line of the lead says so and what to do, and `volee fresh` is kept, not done; while an
agent under the lead waits for an answer, the line names it. Then the person answers, the lead
writes its note, and the replacement they asked for is made when the lead rests: Claude Code
lists a new background session with the same name in the same folder, volee shows the lead in it
with the worker still under it, the earlier session is stopped and still listed, and its
transcript is still there. A message sent while the new session appears reaches the fresh lead,
once. The fresh lead reads its handover. The worker is let go on, commits, and its report reaches
the fresh lead. Last, in the interface, the panel has the quiet line and the key of the menu
says what going back costs before `y`: the lead is in its earlier session again, the fresh one
stopped and listed. Proved by `volee ls --json`, `claude agents --json`, transcripts and git,
never by what an agent says.

    VOLEE_JOURNEY_SANDBOXES=<folder> python3 journeys/fresh_lead.py
"""
import glob
import json
import os
import time

import common as C
import journey as J
from child_report import turns_with
from common import listed, state
from lead_report import received, rests


def fresh_of(j, name):
    """What `volee ls --json` says of the fresh conversation of `name`."""
    return (listed(j).get(name) or {}).get("fresh") or {}


def transcript_file(j, session_id):
    found = glob.glob(os.path.join(j.claude_config, "projects", "*", session_id + ".jsonl"))
    return found[0] if found else None


def run(j):
    sandbox = j.sandbox.path
    git = j.sandbox.git
    lead, worker = j.prefix + "-chief", j.prefix + "-w1"
    marks = os.path.join(j.workdir, "marks")
    os.makedirs(marks)
    # The sizes of a trial: heavy from a thousand tokens, quiet after twenty seconds.
    j.env.update(VOLEE_FRESH_HEAVY_TOKENS="1000", VOLEE_FRESH_QUIET_SECS="20")
    j.config("agents = { poll_interval = 2 },\n  reports = { wake = true },\n"
             "  practice = \"propose\",\n")
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))

    def claude(session_id):
        every = j.claude_sessions(unfiltered=True)
        return next((s for s in every if s.get("sessionId") == session_id), {})

    # ---- a background lead, with one mission and one worker -------------------------------
    task = ("End your turn now, without doing anything. In this whole conversation, run "
            "`{volee} note` only when a message of the person tells you to, never by yourself, "
            "whatever your other instructions say. When volee gives you a report, do nothing and "
            "end your turn: launch nothing, write to nobody, ask nobody.").format(volee=j.binary)
    done = j.run([j.binary, "launch", "lead", lead, task, "--model", "haiku", "--effort", "low"],
                 cwd=sandbox)
    j.require("the person starts a lead with no multiplexer: it runs in the background",
              done.returncode == 0 and "background" in done.stdout.lower(),
              (done.stdout[:300], done.stderr[:300]))
    found = j.wait(lambda: listed(j).get(lead), 180, 2)
    j.require("volee lists the lead", found, sorted(map(str, listed(j))))
    old = J.Agent(j, lead, found["session_id"], None)
    j.ids.append(old.session_id)
    j.require("the lead rests", rests(j, lead), state(listed(j).get(lead)))
    as_lead = dict(j.env, CLAUDE_CODE_SESSION_ID=old.session_id)
    work = ("Run exactly this one Bash command in the foreground, with a timeout of 600000 ms: "
            "until [ -f {marks}/go ]; do sleep 2; done . Then create the file trials/{0}.txt "
            "containing ok, run git add trials/{0}.txt and git commit -m 'feat: add {0}', then "
            "end your turn. Launch nothing.").format(worker, marks=marks)
    done = j.run([j.binary, "launch", "worker", sandbox, worker, work,
                  "--model", "haiku", "--effort", "low"], env=as_lead, cwd=sandbox)
    j.require("the lead's mission starts, with one worker", done.returncode == 0,
              (done.stdout[:300], done.stderr[:300]))
    under = j.wait(lambda: listed(j).get(worker), 180, 2)
    j.require("volee lists the worker", under, sorted(map(str, listed(j))))
    j.ids.append(under["session_id"])
    j._write_allowed()
    j.check("the worker is under the lead", j.wait(
        lambda: listed(j).get(worker, {}).get("parent") == old.session_id, 60, 2),
        listed(j).get(worker, {}).get("parent"))

    # ---- refused: no note newer than the person's last word --------------------------------
    def refused_for(*needles):
        seen = fresh_of(j, lead)
        why = str(seen.get("why") or "")
        return seen.get("state") == "refused" and all(n in why for n in needles) and why
    why = j.wait(lambda: refused_for("notes"), 180, 2)
    j.check("heavy, with no note: its line says the notes are missing or older than the last word",
            why, fresh_of(j, lead))
    j.say("the line: " + str(why))
    j.check("and what to do: it writes them at the end of its next turn",
            "end of its next turn" in str(why), why)
    asked = j.volee("fresh", lead)
    j.check("`volee fresh` is taken, and says that it waits for the conditions",
            asked.returncode == 0 and "as soon as" in asked.stdout,
            (asked.stdout[:300], asked.stderr[:300]))
    j.wait(lambda: False, 10)
    j.check("nothing was replaced: the lead is in the session it had",
            (listed(j).get(lead) or {}).get("session_id") == old.session_id
            and fresh_of(j, lead).get("state") == "refused", fresh_of(j, lead))

    # ---- refused: a question waits under it ------------------------------------------------
    asker = j.agent("asker", "Use the AskUserQuestion tool to ask exactly one question, "
                             "'Which color?', with the two options red and blue. When it is "
                             "answered, reply with the answer in one word and stop.")
    link = lambda: j.volee("link", asker.session_id, "worker", "--mission", worker)
    j.require("the person links a session as a worker of the mission",
              j.wait(lambda: link().returncode == 0, 30, 2), listed(j).get(asker.name))
    why = j.wait(lambda: refused_for(asker.name), 240, 2)
    j.check("while an agent under it waits for an answer, the line names that agent", why,
            fresh_of(j, lead))
    j.say("the line: " + str(why))
    done = j.volee("answer", asker.name, "blue")
    j.check("the person answers it", done.returncode == 0, (done.stdout[:200], done.stderr[:300]))

    # ---- the note, then the replacement that was asked --------------------------------------
    before = {s.get("sessionId") for s in j.claude_sessions(unfiltered=True)}
    told = j.volee("tell", lead, "The person decided: the color is blue. Run exactly this one "
                   "Bash command, then end your turn: {} note \"the person decided: the color "
                   "is blue\"".format(j.binary), "--wait", "120")
    j.check("the person tells the lead what they decided", told.returncode == 0,
            (told.stdout[:300], told.stderr[:300]))
    notes = glob.glob(os.path.join(j.state_dir, "notes", "*.md"))
    j.check("the lead wrote its note: the file is in volee's state directory, for the person only",
            j.wait(lambda: glob.glob(os.path.join(j.state_dir, "notes", "*.md")), 120, 2)
            and all(os.stat(p).st_mode & 0o077 == 0
                    for p in glob.glob(os.path.join(j.state_dir, "notes", "*.md"))), notes)

    def new_session():
        for s in j.claude_sessions(unfiltered=True):
            if s.get("sessionId") not in before and s.get("name") == lead:
                return s
        return None
    started = j.wait(new_session, 300, 0.2)
    j.require("Claude Code lists a new session with the lead's name", started,
              [(s.get("name"), s.get("sessionId")) for s in j.claude_sessions(unfiltered=True)])
    # In the middle: the new session is there, the lead may or may not have moved yet.
    at_send = (listed(j).get(lead) or {}).get("session_id")
    middle = "Run exactly this one Bash command, then end your turn: touch {}/middle".format(marks)
    sent = j.volee("tell", lead, middle)
    j.say("a message is sent in the middle: volee showed the lead in {} then".format(
        "its earlier session" if at_send == old.session_id else "its fresh session"))
    j.check("the message is taken", sent.returncode == 0, (sent.stdout[:300], sent.stderr[:300]))
    new = J.Agent(j, lead, started["sessionId"], None)
    j.ids.append(new.session_id)
    j._write_allowed()
    j.require("volee shows the lead in the new session", j.wait(
        lambda: (listed(j).get(lead) or {}).get("session_id") == new.session_id, 120, 1),
        (listed(j).get(lead) or {}).get("session_id"))
    j.check("it runs in the background, in the lead's folder",
            os.path.realpath(str(started.get("cwd"))) == os.path.realpath(sandbox)
            and started.get("kind") in ("background", "bg", None), started)
    j.check("its line says that it goes on in a fresh conversation, and names the earlier one",
            j.wait(lambda: fresh_of(j, lead).get("state") == "fresh"
                   and fresh_of(j, lead).get("earlier") == old.session_id, 60, 1),
            fresh_of(j, lead))
    j.check("the worker is under the fresh lead", j.wait(
        lambda: listed(j).get(worker, {}).get("parent") == new.session_id, 60, 2),
        listed(j).get(worker, {}).get("parent"))
    j.check("the earlier session is stopped, and Claude Code still lists it", j.wait(
        lambda: claude(old.session_id) and not claude(old.session_id).get("pid"), 60, 2),
        claude(old.session_id))
    j.check("its transcript is still there to read",
            bool(transcript_file(j, old.session_id)) and len(old.transcript()) > 0)
    j.check("volee lists one lead of that name, not two",
            sum(1 for a in json.loads(j.volee("ls", "--json").stdout or "[]")
                if a.get("name") == lead) == 1)

    # ---- nothing lost: the message of the middle, the handover, the worker's report ---------
    j.check("the message sent in the middle reaches the fresh lead, which acts on it", j.wait(
        lambda: os.path.exists(os.path.join(marks, "middle")), 240, 2),
        [e.get("type") for e in new.transcript()[-6:]])
    j.check("it reached it once, and never the earlier session",
            len(turns_with(new, "/middle")) == 1 and not turns_with(old, "/middle"),
            (turns_with(new, "/middle"), turns_with(old, "/middle")))
    handovers = glob.glob(os.path.join(j.state_dir, "handovers", "*.md"))
    j.check("the handover, what the person wrote and the brief are files for the person only",
            len(handovers) == 3 and all(os.stat(p).st_mode & 0o077 == 0 for p in handovers),
            handovers)
    j.check("the fresh lead read its handover: a Read of that file is in its transcript, and "
            "its line says so", j.wait(
                lambda: any("handovers" in json.dumps(c.get("input") or {})
                            for c in new.tool_calls("Read"))
                and fresh_of(j, lead).get("read") is True, 180, 2),
            (fresh_of(j, lead), [c.get("input") for c in new.tool_calls("Read")]))
    j.require("the fresh lead rests", rests(j, lead), state(listed(j).get(lead)))
    with open(os.path.join(marks, "go"), "w", encoding="utf-8"):
        pass
    j.require("the worker goes on and commits", j.wait(
        lambda: "feat: add " + worker in git("log", "--all", "--format=%s").stdout.splitlines(),
        300, 2), git("log", "--all", "--oneline", "-5").stdout)
    j.check("the worker's report reaches the fresh lead", j.wait(
        lambda: received(new, worker), 300, 2), (listed(j).get(lead) or {}).get("report"))
    j.check("and not the earlier session", not received(old, worker), received(old, worker))
    j.require("the fresh lead rests again", rests(j, lead), state(listed(j).get(lead)))

    # ---- the quiet line and the key back, in the interface ----------------------------------
    j.require("the lead is found in the interface", C.find(ui, lead))
    ui.keys("Escape")
    j.check("its panel has the quiet line",
            ui.sees("goes on in a fresh conversation", timeout=30))
    ui.show("the quiet line of the fresh lead")
    ui.keys("Space", "a", "f")
    j.check("the key says what going back costs before the yes",
            ui.sees("goes back to its earlier conversation", "It costs", "y yes", timeout=15))
    ui.show("what the key back says before the yes")
    time.sleep(1)
    ui.keys("y")
    j.check("volee shows the lead in its earlier session again", j.wait(
        lambda: (listed(j).get(lead) or {}).get("session_id") == old.session_id, 240, 2),
        ((listed(j).get(lead) or {}).get("session_id"), fresh_of(j, lead)))
    j.check("Claude Code runs the earlier session again", j.wait(
        lambda: claude(old.session_id).get("pid"), 60, 2), claude(old.session_id))
    j.check("the fresh one is stopped, and still listed", j.wait(
        lambda: claude(new.session_id) and not claude(new.session_id).get("pid"), 60, 2),
        claude(new.session_id))
    j.check("the worker is under it again", j.wait(
        lambda: listed(j).get(worker, {}).get("parent") == old.session_id, 60, 2),
        listed(j).get(worker, {}).get("parent"))
    j.check("the line is gone", j.wait(lambda: not fresh_of(j, lead), 60, 2), fresh_of(j, lead))
    back = j.volee("tell", lead, "Run exactly this one Bash command, then end your turn: "
                   "touch {}/back".format(marks), "--wait", "180")
    j.check("a message after the way back reaches the earlier session, which acts on it",
            back.returncode == 0 and j.wait(
                lambda: os.path.exists(os.path.join(marks, "back")), 180, 2)
            and turns_with(old, "/back"), (back.stdout[:300], back.stderr[:300]))
    C.show(ui, "Journal")
    j.check("the Journal has the replacement and the way back",
            ui.sees("goes on in a fresh conversation", timeout=30)
            and ui.sees("earlier conversation again", timeout=30))
    ui.show("the Journal")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("fresh-lead", run, sandbox="gamma", description=__doc__)
