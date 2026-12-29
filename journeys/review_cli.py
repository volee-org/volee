"""The change of an agent read from a shell: `volee review` against what git says.

A real haiku worker, started in its own worktree (`claude -w`) of a throwaway
repository, commits one file. The journey then commits on that branch what a real
change holds (a renamed file, a binary one, a file longer than the limit of lines,
more files than the folders stay unfolded for), moves the base, and leaves work that
is not committed. Each time `volee review` is compared with `git diff`: the same
files, the same lines added and removed. Nothing is merged and nothing is marked.

    python3 journeys/review_cli.py
"""
import json
import os
import time

import journey as J

TASK = ("Create the file notes/{name} containing exactly one line: first. Then run "
        "`git add notes/{name}` and `git commit -m \"feat: add a note\"`. Do nothing else on "
        "your own initiative, whatever the result.")

LINES = 2000    # Limits::lines_per_file
UNFOLDED = 300  # Limits::files_unfolded


def numstat(text):
    """`git diff --numstat -M -z`: {path: (added, removed)}, `None` twice for a binary."""
    found, fields, at = {}, text.split("\0"), 0
    while at < len(fields) and fields[at]:
        added, removed, path = fields[at].split("\t", 2)
        if not path:  # a rename: the two names follow
            path, at = fields[at + 2], at + 2
        count = lambda n: None if n == "-" else int(n)
        found[path] = (count(added), count(removed))
        at += 1
    return found


def run(j):
    repo = j.scratch_repository("app")
    name = j.prefix + ".txt"
    worker = j.prefix + "-w"
    branch = "worktree-" + worker
    tree_dir = os.path.join(repo, ".claude", "worktrees", worker)

    def git(*args, cwd=None):
        return j.run(["git", "-C", cwd or repo, *args], env=j.env)

    def write(path, content, binary=False):
        full = os.path.join(tree_dir, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "wb" if binary else "w") as file:
            file.write(content)

    def commit(subject, cwd=None):
        git("add", "-A", cwd=cwd or tree_dir)
        done = git("commit", "-q", "-m", subject, cwd=cwd or tree_dir)
        j.require("the journey commits: " + subject, done.returncode == 0, done.stderr)

    # What the worker starts from: a file to rename, a picture, a long file.
    for path, text in (("src/old_name.py", "".join("line {}\n".format(n) for n in range(60))),
                       ("src/app.py", "def main():\n    return 1\n"),
                       ("Cargo.lock", "one\n")):
        full = os.path.join(repo, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        J.write_text(full, text)
    with open(os.path.join(repo, "logo.png"), "wb") as file:
        file.write(bytes([137, 80, 78, 71, 0, 1, 2, 3]))
    commit("start", cwd=repo)

    # Claude Code makes a worktree only where the person accepted the folder once: the
    # run's own account does, for this repository.
    J.write_claude_json(j.claude_config, [j.workdir, os.path.realpath(repo)])
    j.config()
    j.require("the journey's daemon starts", j.start_daemon())
    # The session works in the throwaway repository, not in the folder of the run.
    j.sandbox = type("Place", (), {"path": repo})()
    try:
        agent = j.agent("w", TASK.format(name=name), mode="acceptEdits",
                        extra=["-w", worker, "--allowedTools", "Bash"])
    finally:
        j.sandbox = None

    def commits():
        return git("log", "--format=%s", "main.." + branch).stdout.splitlines()

    j.require("the worker commits on its own branch", j.wait(commits, 150, 1), commits())
    j.require("the agent finishes its turn", j.wait(agent.resting, 90, 1))

    def review(*args):
        start = time.time()
        done = j.volee("review", agent.name, *args)
        return done, time.time() - start

    def tree(*args):
        done, took = review("--json", *args)
        try:
            return json.loads(done.stdout), took
        except json.JSONDecodeError:
            j.say("volee review said: " + (done.stdout + done.stderr)[:400])
            return None, took

    def same_as_git(what, since=None):
        """The tree of volee against `git diff` of the same two commits."""
        read, took = tree(*(["--since", since] if since else []))
        if not j.check(what + ": volee review answers", read is not None):
            return None
        expected = numstat(git("diff", "--numstat", "-M", "-z", read["from"], read["to"]).stdout)
        seen = {f["path"]: (f.get("added"), f.get("removed")) for f in read["files"]}
        j.check(what + ": the same files, the same lines as git diff ({} files, {:.2f} s)"
                .format(len(expected), took), seen == expected,
                "" if seen == expected else "only git: {} · only volee: {} · differ: {}".format(
                    sorted(set(expected) - set(seen))[:5], sorted(set(seen) - set(expected))[:5],
                    [(p, seen[p], expected[p]) for p in seen
                     if p in expected and seen[p] != expected[p]][:5]))
        base = git("merge-base", "main", branch).stdout.strip()
        if not since:
            j.check(what + ": from the merge base, to the tip of the branch",
                    read["from"] == base
                    and read["to"] == git("rev-parse", branch).stdout.strip())
        totals = (sum(a or 0 for a, _ in expected.values()),
                  sum(r or 0 for _, r in expected.values()))
        j.check(what + ": the totals are the sums",
                (read["counts"]["added"], read["counts"]["removed"]) == totals
                and read["counts"]["files"] == len(expected), read["counts"])
        return read

    # ---- a normal change: what the worker did --------------------------------------
    first, took = review()
    j.say("first answer of volee review, as text: {:.2f} s".format(took))
    j.check("the tree names the file of the worker under its group",
            first.returncode == 0 and "notes/" + name in first.stdout
            and "against main" in first.stdout, (first.stdout + first.stderr)[:400])
    read = same_as_git("a normal change")
    one, _ = review("--file", "notes/" + name)
    j.check("--file prints the line the worker wrote, with its number",
            "+ first" in one.stdout and "@@ -0,0 +1,1 @@" in one.stdout, one.stdout[:300])
    read_at = read["to"] if read else None

    # ---- renamed, binary, mode, a lock file --------------------------------------
    git("mv", "src/old_name.py", "src/new_name.py", cwd=tree_dir)
    write("logo.png", bytes([137, 80, 78, 71, 0, 9, 9, 9, 9]), binary=True)
    write("Cargo.lock", "one\ntwo\n")
    write("src/app.py", "def main():\n    return 2\n\n\ndef more():\n    return 3\n")
    write("tests/test_app.py", "def test_main():\n    assert True\n")
    commit("feat: rename, a picture, a test")
    read = same_as_git("renamed and binary")
    if read:
        by = {f["path"]: f for f in read["files"]}
        j.check("the renamed file names the path it had",
                by.get("src/new_name.py", {}).get("status") == "renamed"
                and by["src/new_name.py"].get("old_path") == "src/old_name.py",
                by.get("src/new_name.py"))
        j.check("the picture is binary, without lines",
                by.get("logo.png", {}).get("binary") is True
                and by["logo.png"].get("added") is None, by.get("logo.png"))
        j.check("tests come first, the lock file last and folded",
                read["files"][0]["path"] == "tests/test_app.py"
                and read["files"][-1]["path"] == "Cargo.lock"
                and read["groups"][-1]["folded"] is True,
                [f["path"] for f in read["files"]])
    picture, _ = review("--file", "logo.png")
    j.check("the diff of the picture says there are no lines",
            "a binary file: there are no lines to show" in picture.stdout, picture.stdout[:200])
    moved, _ = review("--file", "src/new_name.py")
    j.check("the diff of the renamed file says where it was",
            "was src/old_name.py" in moved.stdout
            and "moved from src/old_name.py, the content is the same" in moved.stdout,
            moved.stdout[:300])

    # ---- what changed since the commit that was read ---------------------------
    if read_at:
        since = same_as_git("since the first reading", since=read_at)
        if since:
            j.check("the file read before is not in it",
                    "notes/" + name not in [f["path"] for f in since["files"]])

    # ---- a file over the limit of lines ----------------------------------------
    write("src/long.py", "".join("value_{} = {}\n".format(n, n) for n in range(LINES + 1500)))
    commit("feat: a long file")
    same_as_git("a long file")
    long, took = tree("--file", "src/long.py")
    if j.check("the long file is read ({:.2f} s)".format(took), long is not None):
        sent = sum(len(h["lines"]) for h in long["hunks"])
        j.check("it is cut at {} lines, and says what is left".format(LINES),
                sent == LINES and long["lines"] == LINES + 1500
                and long["rest"] == {"offset": LINES, "lines": 1500}, (sent, long.get("rest")))
        rest, _ = tree("--file", "src/long.py", "--offset", str(LINES))
        last = rest["hunks"][-1]["lines"][-1] if rest and rest["hunks"] else {}
        j.check("the rest is loaded, down to the last line of the file",
                rest is not None and rest.get("rest") is None
                and last.get("new") == LINES + 1500
                and last.get("text") == "value_{0} = {0}".format(LINES + 1499), last)
    text, _ = review("--file", "src/long.py")
    j.check("as text, the last line says how to print the rest",
            "1500 more lines: " in text.stdout
            and "--file src/long.py --offset {}".format(LINES) in text.stdout,
            text.stdout[-200:])

    # ---- more files than the folders stay unfolded for -------------------------
    for n in range(UNFOLDED + 60):
        write("pkg/part{:02}/mod{:03}.py".format(n % 12, n), "x = {}\ny = {}\n".format(n, n))
    commit("feat: many files")
    start = time.time()
    many = same_as_git("more than {} files".format(UNFOLDED))
    j.say("a tree of {} files, read twice and compared: {:.2f} s".format(
        many and many["counts"]["files"], time.time() - start))
    if many:
        j.check("the folders start folded", many["folders_folded"] is True)
    folded, took = review()
    j.say("the tree of the large change as text: {:.2f} s".format(took))
    j.check("as text the folders hold on one line each, and --all lists the files",
            "the folders are folded" in folded.stdout and "pkg/part00/" in folded.stdout
            and "mod000.py" not in folded.stdout
            and "pkg/part00/mod000.py" in review("--all")[0].stdout, folded.stdout[-300:])

    # ---- the base moved ---------------------------------------------------------
    J.write_text(os.path.join(repo, "src", "app.py"), "def main():\n    return 100\n")
    J.write_text(os.path.join(repo, "elsewhere.md"), "# on main only\n")
    commit("feat: main goes on", cwd=repo)
    after = same_as_git("the base moved")
    if after:
        j.check("what main did meanwhile is not in the change",
                "elsewhere.md" not in [f["path"] for f in after["files"]]
                and after["from"] != git("rev-parse", "main").stdout.strip())

    # ---- work that is not committed ---------------------------------------------
    write("src/app.py", "def main():\n    return 2\n\n\ndef more():\n    return 4\n")
    write("scratch.txt", "not committed\n")
    edited = same_as_git("work not committed")
    if edited:
        by = {f["path"]: f for f in edited["files"]}
        j.check("the file edited in the worktree is said, and the new one is listed apart",
                by["src/app.py"].get("edited") is True
                and edited.get("uncommitted") == ["scratch.txt"]
                and edited["counts"]["edited"] == 2,
                (by["src/app.py"].get("edited"), edited.get("uncommitted")))
        said, _ = review("--all")
        j.check("as text: edited, not committed",
                "edited, not committed" in said.stdout
                and "in no commit of the change\n  scratch.txt" in said.stdout)

    # ---- the parts --------------------------------------------------------------
    parts, _ = review("--parts")
    j.check("a repository without manifests has no part, and says there is nothing to draw",
            parts.returncode == 0 and "0 parts touched" in parts.stdout
            and "nothing to draw" in parts.stdout, (parts.stdout + parts.stderr)[:300])

    # ---- what is not there ---------------------------------------------------------
    missing, _ = review("--file", "not/there.py")
    j.check("a file that is not in the change is an error that names the branch",
            missing.returncode != 0 and branch in missing.stderr, missing.stderr[:200])
    nobody = j.volee("review", "nobody-" + j.prefix)
    j.check("an agent nobody knows is an error", nobody.returncode != 0, nobody.stderr[:200])
    j.check("nothing was merged: main has what the journey put there, and no more",
            git("log", "--format=%s", "main").stdout.splitlines()
            == ["feat: main goes on", "start", "init"])


if __name__ == "__main__":
    J.main("review-cli", run, description=__doc__)
