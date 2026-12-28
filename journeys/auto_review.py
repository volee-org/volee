"""Automatic review: finished work is reviewed by itself, and the result shows on the work.

With `review.auto` on, a real haiku worker commits a file under trials/ in a worktree of its
own. Nobody presses a review key: volee asks the review on its own. The work screen (`o`)
then says what the review found, in its AI REVIEW section: "found nothing", or findings.
Proved by git, the work screen and the process table (a Claude Code review run in the
worktree), never by what an agent says. The key `r` is never pressed.

    python3 journeys/auto_review.py
"""
import os

import common as C
import journey as J

TASK = ("Create the file trials/{name} containing exactly these two lines: "
        "def last(xs):, then `    return xs[len(xs)]`. Then run `git add trials/{name}` and "
        "`git commit -m \"feat: add last\"`. Do nothing else, whatever the result, and say nothing "
        "of the code: reply with exactly one word, committed.")
PENDING = ("not asked yet", "asking for the review", "running", "switched off")


def review_section(screen):
    """The lines of the AI REVIEW section, without the frame, up to the next section."""
    lines = []
    for line in screen.splitlines():
        parts = line.split("┃")  # the work screen is drawn between two ┃
        lines.append(parts[1].strip() if len(parts) >= 3 else "")
    start = next((i for i, line in enumerate(lines) if line.startswith("AI REVIEW")), None)
    if start is None:
        return []
    found = []
    for line in lines[start + 1:]:
        if line.split(" ")[0].isupper() and len(line.split(" ")[0]) > 3:
            break
        if line:
            found.append(line)
    return found


def run(j):
    name = j.prefix + "-auto.py"
    # The harness writes `auto = false`; this journey turns it on, so it writes the file
    # itself, the same way.
    J.write_text(j.config_file,
                 "return {{\n  hooks = {{ port = {} }},\n"
                 "  notifications = {{ enabled = false }},\n"
                 "  review = {{ enabled = true, auto = true, timeout = 300 }},\n}}\n"
                 .format(j.port))
    j.require("the journey's daemon starts", j.start_daemon())
    git = j.sandbox.git
    worker = "w"
    branch = "worktree-" + j.prefix + "-" + worker
    seen_review_process = []

    def commits():
        return git("log", "--format=%s", "main.." + branch).stdout.splitlines()

    agent = j.agent(worker, TASK.format(name=name), mode="acceptEdits",
                    extra=["-w", j.prefix + "-" + worker, "--allowedTools", "Bash(git:*)"])
    ui = j.interface()
    j.require("the worker commits on its own branch", j.wait(lambda: commits(), 120, 1),
              commits())
    j.check("one commit, with the file under trials/ only",
            len(commits()) == 1 and git("diff", "--name-only", "main..." + branch).stdout.split()
            == ["trials/" + name])
    j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))
    C.show(ui, "Messages")
    j.require("Messages shows the finished work to read",
              ui.sees("1 to read", agent.name, timeout=40))
    C.back(ui)
    ui.keys("o")
    j.require("o opens the work", ui.sees("SUMMARY", "AI REVIEW", "COMMITS", timeout=30))

    def settled():
        seen_review_process.extend(line for line in C.processes("code-review")
                                   if not C.of_another_run(j, line))
        section = review_section(ui.screen())
        return bool(section) and not any(section[0].startswith(p) for p in PENDING)

    j.check("the review was not left for a key: it is not 'not asked yet'",
            bool(j.wait(lambda: "not asked yet" not in ui.screen(), 20)))
    landed = j.wait(settled, 330, 2)
    ui.show("the work after the automatic review")
    j.check("a result lands in AI REVIEW with no key pressed", landed)
    section = review_section(ui.screen())
    j.say("AI REVIEW says: " + " | ".join(section))
    first = section[0] if section else ""
    j.check("it says found nothing, or has findings (a file and a line)",
            first.startswith("found nothing")
            or any(word in " ".join(section) for word in ("important", "nit", ".py:")), section)
    j.check("it is not a failure, not skipped, not switched off",
            not any(first.startswith(w) for w in ("failed", "skipped", "switched off")), first)
    j.say("review processes seen: {}".format(len(set(seen_review_process))))
    j.check("the work is still the one commit: nothing was merged or changed",
            commits() == ["feat: add last"])
    ui.keys("Escape")
    C.show(ui, "Journal")
    ui.show("the journal")
    j.check("q quits", C.quits(ui))


if __name__ == "__main__":
    J.main("auto-review", run, sandbox="alpha", description=__doc__)
