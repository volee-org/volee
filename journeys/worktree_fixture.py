"""Repositories with many worktrees, made by a script, and a fake `gh` that is slow.

Used by the journey `many_worktrees` and by the measures of the Worktrees screen:

    python3 journeys/worktree_fixture.py <new folder> [worktrees] [repositories]
"""
import json
import os
import stat
import subprocess
import sys

ENV = dict(os.environ, GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_SYSTEM="/dev/null",
           GIT_AUTHOR_NAME="j", GIT_AUTHOR_EMAIL="j@example.invalid",
           GIT_COMMITTER_NAME="j", GIT_COMMITTER_EMAIL="j@example.invalid")

# Answers after a second, like a forge over a network, and writes each call down.
GH = """#!/bin/sh
echo "$@" >> "{log}"
case "$1 $2" in
  "--version "*) echo "gh version 2.80.0 (fake)"; exit 0;;
  "auth status") exit 0;;
esac
sleep {delay}
case "$*" in *"--state merged"*) cat "$0.merged" 2>/dev/null && exit 0;; esac
echo "[]"
"""


def git(path, *args):
    done = subprocess.run(["git", "-C", path, *args], env=ENV, capture_output=True, text=True,
                          check=False)
    if done.returncode != 0:
        raise RuntimeError("git {}: {}".format(" ".join(args), done.stderr))
    return done.stdout.strip()


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(text)


def commit(path, name, text):
    write(os.path.join(path, name), text)
    git(path, "add", "-A")
    git(path, "commit", "-q", "-m", name)


def fake_gh(path, log, delay=1):
    """Writes a `gh` at `path` that knows no pull request and takes `delay` seconds."""
    write(path, GH.format(log=log, delay=delay))
    os.chmod(path, os.stat(path).st_mode | stat.S_IXUSR)


def held_by_merged(path, gh, branches, number=9):
    """`branches` went into a branch `sprint`, which a merged pull request took: main has its
    squash, then changed the same files. Only the fake `gh` can say that their work landed."""
    tree = os.path.join(os.path.dirname(path), "sprint")
    git(path, "worktree", "add", "-q", "-b", "sprint", tree, "main")
    for branch in branches:
        git(tree, "merge", "-q", "--no-ff", "-m", "merge " + branch, branch)
    head = git(tree, "rev-parse", "HEAD")
    git(path, "worktree", "remove", tree)
    git(path, "merge", "-q", "--squash", "sprint")
    git(path, "commit", "-q", "-m", "sprint (#{})".format(number))
    merge = git(path, "rev-parse", "HEAD")
    for branch in branches:
        write(os.path.join(path, branch + ".txt"), "rewritten since\n")
    git(path, "commit", "-q", "-am", "later")
    git(path, "update-ref", "refs/remotes/origin/main", "main")
    write(gh + ".merged", json.dumps([{
        "number": number, "state": "MERGED", "headRefOid": head, "baseRefName": "main",
        "mergeCommit": {"oid": merge}}]))


def repository(path, worktrees, commits=200, files=300, forge=True):
    """A repository with `worktrees` linked worktrees. By turns: merged, squash-merged,
    not merged, dirty, empty. Returns {branch: path}."""
    os.makedirs(path)
    git(path, "init", "-q", "-b", "main")
    for number in range(files):
        write(os.path.join(path, "src", "f{:03}.txt".format(number)), "line\n" * 40)
    write(os.path.join(path, ".gitignore"), "node_modules/\nlab/\n")
    commit(path, "README.md", "# many\n")
    for number in range(commits):
        git(path, "commit", "-q", "--allow-empty", "-m", "step {}".format(number))
    if forge:  # Never fetched: only its name is read.
        git(path, "remote", "add", "origin", "https://github.invalid/journeys/many.git")
        git(path, "update-ref", "refs/remotes/origin/main", "main")
        git(path, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
    made = {}
    for number in range(worktrees):
        kind = ("merged", "squashed", "open", "dirty", "empty")[number % 5]
        branch = "w{:02}-{}".format(number, kind)
        tree = os.path.join(path, ".claude", "worktrees", branch)
        git(path, "worktree", "add", "-q", "-b", branch, tree, "main")
        made[branch] = tree
        if kind != "empty":
            commit(tree, branch + ".txt", branch + "\n")
        if kind == "dirty":
            write(os.path.join(tree, "notes.txt"), "not committed\n")
    for branch in made:
        if branch.endswith("-merged"):
            git(path, "merge", "-q", "--no-ff", "-m", "merge " + branch, branch)
        elif branch.endswith("-squashed"):
            git(path, "merge", "-q", "--squash", branch)
            git(path, "commit", "-q", "-m", "squash " + branch)
    if forge:
        git(path, "update-ref", "refs/remotes/origin/main", "main")
    return made


if __name__ == "__main__":
    root = os.path.abspath(sys.argv[1])
    trees = int(sys.argv[2]) if len(sys.argv) > 2 else 60
    repositories = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    fake_gh(os.path.join(root, "bin", "gh"), os.path.join(root, "gh.log"))
    each, more = divmod(trees, repositories)
    for index in range(repositories):
        repository(os.path.join(root, "repo{:02}".format(index)), each + (index < more))
    print(root)
