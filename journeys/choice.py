#!/usr/bin/env python3
"""Which journeys a change of the code asks for. In doubt, a journey is played.

    python3 journeys/choice.py --since v0.30.0            # what would be played, and why
    python3 journeys/choice.py --since v0.30.0 --until <commit>

It plays nothing and decides nothing: a version is released on what RELEASING.md says.

The rule, `choose`, is a pure function. A journey is left out only when every file that changed is
known to be seen by none. A file nobody described asks for every journey, so a new file does too.

- ALWAYS is played whatever changed: the short gate, and all that merges, removes, answers a
  permission or writes settings, for the person or for an agent.
- NOTHING are the files that no journey can see: pages, tests, pictures of the tests. The version
  of volee, and the tests written at the end of a file of code, count as nothing too.
- A journey whose own script changed, or a script it imports, is played.
- Anything else asks for everything. No part of volee is said to reach only some journeys: the
  colours of the terminal, read by `theme.rs`, once failed a journey about who the person is.

What it cannot see: another version of Claude Code, or other models. Either asks for everything, and
the person who reads the result says whether they are the same as when the base was played.
"""
import argparse
import ast
import json
import os
import re
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))

ALWAYS = {
    "merges": ["finished-work", "lead-acts", "messages-screen", "mission", "mission-branch",
               "mission-actions", "one-mission", "between-agents", "rename-mission"],
    "removes or ends": [
        "worktrees", "close-by-lead", "close-frozen", "close-keeps-sensitive", "close-programs",
        "close-programs-bg", "close-decisions", "closed-left", "closed-while-alive", "free-room",
        "many-worktrees", "set-aside", "lead-sets-aside", "under-way", "end-agent", "end-lead",
        "end-background", "lead-first-turn", "lead-first-turn-nomux", "duplicates"],
    "answers a permission or a question, or says who is the person": [
        "permission", "permission-keys", "question", "question-nomux", "who-calls",
        "who-is-the-person", "lead-answers", "setup-read-refusal", "setup-read-refusal-nomux"],
    "writes settings": [
        "first-run", "setup-screens", "setup-ai", "setup-tui-ai", "setup-end-nomux",
        "connection-update", "upgrade-safety", "legacy-hooks", "command-hooks", "settings",
        "themes-cli", "sound", "tune-change", "tune-cut", "tune-window", "cli", "prepare"],
}

# No journey runs any of it, nor reads it.
NOTHING = [
    r"docs/", r"\.github/", r"[^/]+\.md$", r"LICENSE[^/]*$", r"(cliff|deny|typos|_typos|\.typos)\.toml$",
    r"justfile$", r"dist-workspace\.toml$", r"\.gitignore$",
    r"crates/[^/]+/tests/", r"crates/.*/snapshots/", r"crates/.*\.snap$",
    r"crates/.*/tests/[^/]+\.rs$", r"crates/.*/([a-z_]+_)?tests\.rs$",
    r"journeys/(README\.md|durations\.json|harness_selftest\.py|choice(_selftest)?\.py)$",
    r"journeys/perf[^/]*(/|$)",
]

TESTS_AT_THE_END = re.compile(r"^#\[cfg\(test\)\]\nmod [a-z_]+ \{\n.*?^\}\n?", re.S | re.M)


# ---- the rule: no file is read, no command is run --------------------------------------------------

def without_tests(source):
    """`source` without the tests written in the same file."""
    return TESTS_AT_THE_END.sub("", source)


def without_version(text):
    """A Cargo file without the version of volee itself, which each release changes."""
    text = re.sub(r'(name = "volee[^"]*"\n)version = "[^"]*"', r"\1version", text)
    text = re.sub(r'(\[workspace\.package\]\n(?:[^\[]*\n)?)version = "[^"]*"', r"\1version", text)
    return re.sub(r'(?m)^(volee-[a-z]+ = \{.*?)version = "[^"]*"', r"\1version", text)


def seen(path, before, after):
    """Whether a journey may see the change of a file. In doubt, yes."""
    if any(re.match(pattern, path) for pattern in NOTHING):
        return False
    if before is not None and after is not None:
        if path.endswith(".rs"):
            return without_tests(before) != without_tests(after)
        if os.path.basename(path) in ("Cargo.toml", "Cargo.lock"):
            return without_version(before) != without_version(after)
    return True


def choose(changes, journeys, short, scripts):
    """Which of `journeys` to play, each with its reasons: {name: [why]}. The others are left out.

    `changes`: [(path, text before or None, text after or None)]. `short`: always played.
    `scripts`: {journey: the files of journeys/ it is made of}.
    """
    played = {name: [] for name in journeys}
    for name in short:
        played[name].append("always: the short gate")
    for what, names in ALWAYS.items():
        for name in names:
            played[name].append("always: it " + what)
    for path, before, after in changes:
        if path.startswith("journeys/") and path.endswith(".py"):
            users = [name for name in journeys if os.path.basename(path) in scripts[name]]
            if users:
                for name in users:
                    played[name].append("its script: " + path)
                continue
        if seen(path, before, after):
            for name in journeys:
                played[name].append("every journey may go through " + path)
    return {name: whys for name, whys in played.items() if whys}


# ---- what the rule is told -------------------------------------------------------------------------

def scripts_of(names):
    """The files of journeys/ each journey is made of: its own, and all they import."""
    imported = {}
    for file in os.listdir(HERE):
        if file.endswith(".py"):
            with open(os.path.join(HERE, file), encoding="utf-8") as text:
                tree = ast.parse(text.read())
            found = set()
            for node in ast.walk(tree):
                if isinstance(node, ast.Import):
                    found |= {name.name + ".py" for name in node.names}
                elif isinstance(node, ast.ImportFrom):
                    found.add((node.module or "") + ".py")
            imported[file] = found
    made_of = {}
    for name in names:
        seen, todo = set(), [name.replace("-", "_") + ".py"]
        while todo:
            file = todo.pop()
            if file in imported and file not in seen:
                seen.add(file)
                todo += imported[file]
        made_of[name] = seen
    return made_of


def git(*words):
    return subprocess.run(["git", "-C", HERE] + list(words), check=True, capture_output=True,
                          text=True, errors="replace").stdout


def changes_between(since, until=None):
    """What changed from `since` to `until`, or to the files as they are now, the new ones included."""
    top = git("rev-parse", "--show-toplevel").strip()
    span = [since] + ([until] if until else [])
    listed = git("-C", top, "diff", "--no-renames", "--name-status", "-z", *span).split("\0")
    pairs = list(zip(listed[0::2], listed[1::2]))
    if until is None:
        new = git("-C", top, "ls-files", "--others", "--exclude-standard", "-z").split("\0")
        pairs += [("A", path) for path in new if path]
    changes = []
    for status, path in pairs:
        before = after = None
        if path.endswith((".rs", ".toml", ".lock")):
            if status != "A":
                before = git("show", "{}:{}".format(since, path))
            if status != "D" and until:
                after = git("show", "{}:{}".format(until, path))
            elif status != "D":
                with open(os.path.join(top, path), encoding="utf-8", errors="replace") as file:
                    after = file.read()
        changes.append((path, before, after))
    return changes


def report(played, journeys, seconds):
    """The lines a person reads: each journey with its first reason, then what is left out."""
    lines = []
    for name in journeys:
        whys = played.get(name)
        if whys:
            more = " (and {} more)".format(len(whys) - 1) if len(whys) > 1 else ""
            lines.append("PLAY  {:<24} {:>4} s  {}{}".format(name, seconds.get(name, 0), whys[0], more))
    left = [name for name in journeys if name not in played]
    for name in left:
        lines.append("LEAVE {:<24} {:>4} s  no journey sees what changed".format(
            name, seconds.get(name, 0)))
    total = sum(seconds.get(name, 0) for name in journeys)
    saved = sum(seconds.get(name, 0) for name in left)
    lines.append("{} of {} journeys to play. {:.0f} minutes of journeys left out of {:.0f}, one "
                 "after the other.".format(len(played), len(journeys), saved / 60, total / 60))
    return lines


def main():
    import run
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--since", required=True, help="the commit or the tag they last passed on")
    parser.add_argument("--until", help="another commit than the files as they are now")
    args = parser.parse_args()
    names = [name for name in run.JOURNEYS if not run.needs_rex(name)]
    with open(os.path.join(HERE, "durations.json"), encoding="utf-8") as file:
        seconds = json.load(file)
    played = choose(changes_between(args.since, args.until), names, run.SHORT, scripts_of(names))
    print("\n".join(report(played, names, seconds)))
    print("Only if Claude Code and the models are those {} was played with: otherwise, all of them."
          .format(args.since))


if __name__ == "__main__":
    main()
