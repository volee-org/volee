"""A lead that has grown heavy gets a fresh conversation, and one key goes back (ADR 0080).

With no multiplexer, the person starts a lead in the background (haiku) and, as that lead, a
mission with one worker that waits for a file before it commits. The daemon of the run calls a
conversation heavy from a thousand tokens (`VOLEE_FRESH_HEAVY_TOKENS`), so that the lead is
heavy at once, and its cache is warm. With no note, a fresh conversation is offered and its
line says that one turn writes its notes first: nothing is asked of the lead before the yes.
While an agent under the lead waits for an answer, the line names it, and a yes given then is
kept. Once the person answered, volee asks the lead for its notes (one message, once), the lead
writes them with `volee note`, and the replacement is made when it rests: Claude Code
lists a new background session with the same name in the same folder, volee shows the lead in it
with the worker still under it, the earlier session is stopped and still listed, and its
transcript is still there. A message sent while the new session appears reaches the fresh lead,
once. The brief the fresh lead starts with holds its handover and its notes. The worker is let go on, commits, and its report reaches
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
    task = ("Reply with the single word ready and end your turn, without doing anything. When "
            "volee gives you a report, reply with the single word noted and end your turn: launch "
            "nothing, write to nobody, ask nobody, and never end a turn with a question.")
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

    # ---- heavy and warm, with no note: offered, and the note is said to come first ---------
    def ready():
        seen = fresh_of(j, lead)
        return seen.get("state") == "ready" and seen
    seen = j.wait(ready, 180, 2)
    j.check("heavy, warm, with no note: a fresh conversation is offered, after one turn that "
            "writes its notes", seen and seen.get("note") is True, fresh_of(j, lead))
    j.check("nothing was asked of the lead before the yes: no turn of volee's in its transcript",
            not turns_with(old, "From volee"), turns_with(old, "From volee"))
    j.check("and no note was written", not glob.glob(os.path.join(j.state_dir, "notes", "*.md")))

    # ---- refused: a question waits under it ------------------------------------------------
    def refused_for(*needles):
        seen = fresh_of(j, lead)
        why = str(seen.get("why") or "")
        return seen.get("state") == "refused" and all(n in why for n in needles) and why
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
    asked = j.volee("fresh", lead)
    j.check("a yes given then is kept, not done", asked.returncode == 0
            and (listed(j).get(lead) or {}).get("session_id") == old.session_id,
            (asked.stdout[:300], asked.stderr[:300]))
    before = {s.get("sessionId") for s in j.claude_sessions(unfiltered=True)}
    done = j.volee("answer", asker.name, "blue")
    j.check("the person answers it", done.returncode == 0, (done.stdout[:200], done.stderr[:300]))

    # ---- the yes: volee asks for the notes, then replaces ------------------------------------
    j.check("on the yes, volee asks the lead for its notes: one turn of volee's in its transcript",
            j.wait(lambda: len(turns_with(old, "It starts from your notes")) == 1, 300, 2),
            (fresh_of(j, lead), turns_with(old, "It starts from your notes")))
    j.check("the lead writes its note: the file is in volee's state directory, for the person only",
            j.wait(lambda: glob.glob(os.path.join(j.state_dir, "notes", "*.md")), 180, 2)
            and all(os.stat(p).st_mode & 0o077 == 0
                    for p in glob.glob(os.path.join(j.state_dir, "notes", "*.md"))),
            fresh_of(j, lead))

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
    j.check("the message sent in the middle reaches the fresh lead, once", j.wait(
        lambda: len(turns_with(new, "/middle")) == 1, 240, 2),
        [e.get("type") for e in new.transcript()[-6:]])
    j.check("and never the earlier session", not turns_with(old, "/middle"),
            turns_with(old, "/middle"))
    # What it does of it is the model's: a small one may doubt a message that volee relays.
    j.say("the fresh lead acted on it: {}".format(
        bool(j.wait(lambda: os.path.exists(os.path.join(marks, "middle")), 60, 2))))
    handovers = glob.glob(os.path.join(j.state_dir, "handovers", "*.md"))
    j.check("the handover, what the person wrote and the brief are files for the person only",
            len(handovers) == 3 and all(os.stat(p).st_mode & 0o077 == 0 for p in handovers),
            handovers)
    def text(path):
        with open(path, encoding="utf-8") as file:
            return file.read()
    brief = next((text(p) for p in handovers if p.endswith("-brief.md")), "")
    whole = next((text(p) for p in handovers if not p.endswith(("-brief.md", "-said.md"))), "?")
    notes = "".join(text(p) for p in glob.glob(os.path.join(j.state_dir, "notes", "*.md")))
    j.check("the brief the fresh lead starts with holds its handover and its notes, whole",
            "YOU GO ON FROM AN EARLIER CONVERSATION" in brief and whole.strip() in brief
            and notes.strip() and notes.strip() in brief, (len(brief), len(whole), len(notes)))
    j.check("the handover names the worker under the lead and its mission",
            worker in whole, whole[:600])
    j.check("its line does not say that the handover is unread",
            fresh_of(j, lead).get("read") is True, fresh_of(j, lead))
    j.say("the fresh lead opened the handover file by itself: {}".format(any(
        "handovers" in json.dumps(c.get("input") or {}) for c in new.tool_calls("Read"))))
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
            ui.sees("goes on in a", "earlier one was heavy)", timeout=30))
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
    j.check("its line no longer says fresh: it is a heavy lead again, offered as before",
            j.wait(lambda: fresh_of(j, lead).get("state") != "fresh", 60, 2), fresh_of(j, lead))
    back = j.volee("tell", lead, "Reply with the single word plum.", "--wait", "180")
    j.check("a message after the way back reaches the earlier session",
            back.returncode == 0 and j.wait(lambda: turns_with(old, "plum"), 180, 2),
            (back.stdout[:300], back.stderr[:300]))
    C.show(ui, "Journal")
    j.check("the Journal has the replacement and the way back",
            ui.sees("goes on in a fresh conversation", timeout=30)
            and ui.sees("earlier conversation again", timeout=30))
    ui.show("the Journal")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("fresh-lead", run, sandbox="gamma", description=__doc__)
