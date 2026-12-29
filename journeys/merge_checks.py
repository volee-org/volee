"""Nothing merges by itself, nor for a lead, before the checks of its pull request passed.

Five haiku workers commit on their own branch, under a lead. The forge is a fake `gh`, which
gives each branch a pull request and its checks: one that fails, one that runs and then
passes, none at all, some that cannot be read, and none yet right after the push. The lead
asks to merge each with `volee merge`, then the person's rules let low risks merge by
themselves. Only what is green goes, once it was read green twice, a
minute apart. A project that has no checks is not held for ever: two
minutes after volee first saw the commit in its pull request, none is none. What waits writes
no line in the Journal, what is refused writes one, and is not tried again. The person still
merges what they want. Proved by the calls `gh` got, with their times, and by the Journal.

    python3 journeys/merge_checks.py
"""
import json
import os
import sqlite3
import stat
import time

import journey as J

# How long an empty list of checks may only be a late one, and how often volee looks again.
UNKNOWN, LOOKS = 120, 60
TASK = ("Create the file trials/{0} containing exactly one line: first. Then run `git add "
        "trials/{0}` and `git commit -m \"docs: add {0}\"`. Nothing else, whatever the result.")
RUNS = [{"__typename": "CheckRun", "name": "test", "status": "IN_PROGRESS", "conclusion": ""}]
PASSES = [{"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "SUCCESS"}]
FAILS = [{"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "FAILURE"}]
UNREADABLE = None  # `null`, which `gh` never writes for a project without checks.

# It answers what the real one is asked by volee, and writes down each call with its time.
GH = '''#!/usr/bin/env python3
import json, os, subprocess, sys, time
HERE = {here!r}
words = sys.argv[1:]


def log(**what):
    with open(os.path.join(HERE, "gh.log"), "a") as file:
        file.write(json.dumps(dict(what, at=time.time(), words=words)) + "\\n")


def requests():
    kept = json.load(open(os.path.join(HERE, "gh.json")))
    for branch, (number, checks) in kept.items():
        tip = subprocess.run(["git", "rev-parse", "--verify", "--quiet", "refs/heads/" + branch],
                             capture_output=True, text=True).stdout.strip()
        if tip:
            merged = os.path.exists(os.path.join(HERE, "merged-{{}}".format(number)))
            yield {{"number": number, "url": "https://github.invalid/journeys/alpha/pull/{{}}".format(number),
                   "state": "MERGED" if merged else "OPEN", "isDraft": False,
                   "statusCheckRollup": checks, "headRefOid": tip, "headRefName": branch,
                   "baseRefName": "main", "headRepository": {{"name": "alpha"}},
                   "headRepositoryOwner": {{"login": "journeys"}}, "mergeCommit": None}}


def option(name):
    return next((w.split("=", 1)[1] for w in words if w.startswith(name + "=")),
                words[words.index(name) + 1] if name in words else None)


if words[:1] == ["--version"]:
    print("gh version 2.80.0 (fake)")
elif words[:2] == ["auth", "status"]:
    pass
elif words[:2] == ["repo", "view"]:
    print(json.dumps({{"mergeCommitAllowed": True, "squashMergeAllowed": True, "rebaseMergeAllowed": True}}))
elif words[:2] == ["pr", "list"]:
    head, state = option("--head"), (option("--state") or "open").upper()
    found = [one for one in requests() if (not head or one["headRefName"] == head)
             and state in ("ALL", one["state"])]
    log(saw=[one["headRefOid"] for one in found])
    fields = option("--json").split(",")
    print(json.dumps([{{name: one[name] for name in fields}} for one in found]))
elif words[:2] == ["pr", "merge"]:
    number = int(words[2].rsplit("/", 1)[1])
    one = next(one for one in requests() if one["number"] == number)
    if option("--match-head-commit") not in (None, one["headRefOid"]):
        sys.exit("the head moved")
    log(merges=number, checks=one["statusCheckRollup"])
    open(os.path.join(HERE, "merged-{{}}".format(number)), "w").close()
else:
    log(unknown=True)
    sys.exit("fake gh: " + " ".join(words))
'''


class Forge:
    """The fake `gh`: what it says of each branch, and what it was asked."""

    def __init__(self, folder, branches):
        self.folder, self.said = folder, {b: [7 + n, []] for n, b in enumerate(branches)}
        path = os.path.join(folder, "bin", "gh")
        J.write_text(path, GH.format(here=folder))
        os.chmod(path, os.stat(path).st_mode | stat.S_IXUSR)

    def says(self, branch, checks):
        self.said[branch][1] = checks
        path = os.path.join(self.folder, "gh.json")
        J.write_text(path + ".new", json.dumps(self.said))
        os.replace(path + ".new", path)

    def number(self, branch):
        return self.said[branch][0]

    def calls(self):
        text = J.read_text(os.path.join(self.folder, "gh.log")) or ""
        return [json.loads(line) for line in text.splitlines()]

    def first_seen(self, tip):
        """When it first showed the commit `tip` in its pull request."""
        return next((call["at"] for call in self.calls() if tip in call.get("saw", ())), None)

    def merged(self, branch):
        """The call that merged it, or None."""
        return next((c for c in self.calls() if c.get("merges") == self.number(branch)), None)


def run(j):
    # `origin` is a name that is never fetched: what the sandbox had is given back.
    git = j.sandbox.git
    ref, head = "refs/remotes/origin/main", "refs/remotes/origin/HEAD"
    before = git("rev-parse", "--verify", "--quiet", ref).stdout.strip()
    headed = git("symbolic-ref", "--quiet", head).returncode == 0
    j.require("the sandbox has no remote of its own", not git("remote").stdout.split())
    git("remote", "add", "origin", "https://github.invalid/journeys/alpha.git")
    git("update-ref", ref, "main")
    if not headed:
        git("symbolic-ref", head, ref)
    try:
        _run(j)
    finally:
        if not headed:
            git("symbolic-ref", "--delete", head)
        git("update-ref", ref, before) if before else git("update-ref", "-d", ref)
        git("remote", "remove", "origin")


def _run(j):
    git = j.sandbox.git
    labels = ("fails", "runs", "none", "unread", "late")
    branch = {label: "worktree-{}-{}".format(j.prefix, label) for label in labels}
    forge = Forge(j.workdir, branch.values())
    for label, checks in (("fails", FAILS), ("runs", RUNS), ("none", []), ("unread", UNREADABLE),
                          ("late", [])):
        forge.says(branch[label], checks)
    j.require("the journey's daemon starts", j.start_daemon())
    main = j.sandbox.head()
    lead = j.agent("lead")
    workers = {label: j.agent(label, TASK.format("{}-{}.md".format(j.prefix, label)), mode="acceptEdits",
                              extra=("-w", "{}-{}".format(j.prefix, label), "--allowedTools", "Bash"))
               for label in labels}
    j.require("each worker commits on its branch", j.wait(lambda: all(
        git("rev-list", "--count", "main.." + b).stdout.strip() == "1" for b in branch.values()), 180, 1))
    j.require("and rests", j.wait(lambda: all(w.resting() for w in workers.values()), 120, 1))
    tip = {label: git("rev-parse", b).stdout.strip() for label, b in branch.items()}
    for name, role in [(lead.name, ("lead",))] + [
            (w.name, ("worker", "--lead", lead.name)) for w in workers.values()]:
        done = j.wait(lambda n=name, r=role: j.volee("link", n, *r).returncode == 0, 60, 2)
        j.require("{} is linked: {}".format(name, role[0]), done, j.volee("link", name, *role).stderr)

    def merge(label, *more):
        done = j.run([j.command, "merge", workers[label].name, *more])
        return " ".join((done.stdout + done.stderr).split())

    def at_rest():
        """A report on its workers may wake the lead at any time. What it then asks to do is refused."""
        if "Do you want to proceed?" in lead.pane.screen():
            lead.pane.keys("Escape")
            time.sleep(1)
        return lead.resting()

    def asks(label, *more):
        """The same, asked by the lead: typed with `!` in its terminal, where no model has a say. volee
        reads who calls from the processes."""
        said = os.path.join(j.workdir, "said-" + label)
        j.require("the lead rests", j.wait(lambda: at_rest() and (time.sleep(2) or at_rest()), 90, 1),
                  lead.pane.screen()[-800:])
        lead.pane.keys("!")
        # Claude Code sees the answer too: it would ask to read the file of a command that said nothing.
        lead.pane.type("{} merge {} {} 2>&1 | tee {}; echo over >> {}".format(
            j.command, workers[label].name, " ".join(more), said, said), pause=1)
        lead.pane.keys("Enter")
        j.wait(lambda: (J.read_text(said) or "").endswith("over\n") or (at_rest() and False), 60, 0.5)
        return " ".join((J.read_text(said) or "").split())

    def lines(label):
        """The Journal's lines on the merge of that branch, the oldest first."""
        store = sqlite3.connect("file:" + os.path.join(j.state_dir, "volee.db") + "?mode=ro", uri=True,
                                timeout=5)
        try:
            return [m for m, in store.execute("SELECT message FROM journal WHERE kind = 'merge' "
                                              "AND branch = ? ORDER BY id", (branch[label],))]
        finally:
            store.close()

    # ---- the lead asks ----------------------------------------------------------------------------
    of = {label: "the checks of the pull request #{} ".format(forge.number(b)) for label, b in branch.items()}
    # What is refused for good writes a line, and is then left to the person: asked with `--dry-run`,
    # so that the rule has its own try.
    for label, words, more in (("fails", "fail", ("--dry-run",)),
                               ("unread", "could not be read", ("--dry-run",)),
                               ("runs", "still run", ()), ("late", "are not known yet", ()),
                               ("none", "are not known yet", ())):
        said = asks(label, *more)
        j.check("the lead is refused, {}: {}".format(label, words), of[label] + words in said, said[:300])
        j.check("and nothing was merged: " + label, forge.merged(branch[label]) is None)
    j.check("no line in the Journal for what only waits", not any(map(lines, ("runs", "late", "none"))),
            {label: lines(label) for label in labels})

    # ---- the rules let low risks go ------------------------------------------------------------------
    J.write_text(os.path.join(j.config_dir, "rules.lua"),
                 "return {{ auto_merge = true, auto_merge_repos = {{ {} }} }}\n".format(
                     json.dumps(j.sandbox.path)))
    began = time.time()
    for label, words in (("fails", "fail"), ("unread", "could not be read")):
        j.check("the rule is refused, {}, and the Journal says why".format(label), j.wait(
            lambda n=label: lines(n), LOOKS + 30, 2) and of[label] + words in lines(label)[0], lines(label))
    # Its checks come after the push, as they do on a real forge.
    forge.says(branch["late"], RUNS)
    time.sleep(max(0, began + LOOKS + 15 - time.time()))  # One more look, at least.
    j.check("what runs still waits, with no line", not lines("runs") and not forge.merged(branch["runs"]),
            lines("runs"))
    forge.says(branch["runs"], PASSES)
    green = time.time()
    # Read green twice, a minute apart: some checks may only be about to be listed.
    merged = j.wait(lambda: forge.merged(branch["runs"]), 2 * LOOKS + 30, 1)
    j.check("once green, it is merged", merged, lines("runs"))
    j.check("but at the second look that found it green, a minute later",
            merged and merged["at"] - green >= LOOKS - 1, merged and "{:.0f} s".format(merged["at"] - green))
    j.check("and the Journal says so, in one line", j.wait(
        lambda: ["Merged " + branch["runs"] + " into " in line for line in lines("runs")] == [True], 10),
        lines("runs"))

    merged = j.wait(lambda: forge.merged(branch["none"]), UNKNOWN + LOOKS + 60, 1)
    since = forge.first_seen(tip["none"])
    j.check("a project with no checks is not held for ever", merged, lines("none"))
    j.check("but not before two minutes with none", merged and since and merged["at"] - since >= UNKNOWN - 1,
            merged and since and "{:.0f} s".format(merged["at"] - since))
    j.check("what had none at first, then some that run, waits longer than that",
            time.time() - forge.first_seen(tip["late"]) >= UNKNOWN and not forge.merged(branch["late"])
            and not lines("late"), lines("late"))
    forge.says(branch["late"], PASSES)
    j.check("and goes once they are green", j.wait(lambda: forge.merged(branch["late"]), 2 * LOOKS + 30, 1),
            lines("late"))

    # ---- what was refused is the person's -------------------------------------------------------------
    forge.says(branch["fails"], PASSES)
    time.sleep(LOOKS + 15)
    j.check("a check played again changes nothing by itself: one try for a commit",
            not forge.merged(branch["fails"]) and len(lines("fails")) == 1, lines("fails"))
    forge.says(branch["fails"], FAILS)
    said = merge("fails")
    j.check("the person merges it all the same, checks that fail or not", forge.merged(branch["fails"]), said[:300])
    j.check("everything that merged by itself had checks that pass, or none", all(
        call["checks"] in (PASSES, []) for call in forge.calls()
        if "merges" in call and call["merges"] != forge.number(branch["fails"])))
    # Claude Code has questions of its own for `gh`: who is logged in, the issues of the person.
    strange = [c["words"] for c in forge.calls() if c.get("unknown") and c["words"][0] not in ("auth", "issue")]
    j.check("volee asked nothing that `gh` does not know", not strange, strange)
    j.check("main did not move here: the forge merges", j.sandbox.head() == main)


if __name__ == "__main__":
    J.main("merge-checks", run, sandbox="alpha", description=__doc__)
