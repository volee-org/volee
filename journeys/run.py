"""Runs the journeys, one after the other, on one build of volee.

    python3 journeys/run.py                      every journey but those of Rex
    python3 journeys/run.py --short              the short gate: about ten, a quarter of an hour
    python3 journeys/run.py --only permission    some of them (repeatable)
    python3 journeys/run.py --repeat 3           three times in a row
    python3 journeys/run.py --lanes 3            three at a time, the output of each in a file
    python3 journeys/run.py --volee target/release/volee

The journeys that open panes in Rex run outside the fence. They are left out, and named as not
run, unless the person chooses them with VOLEE_JOURNEY_UNFENCED=1.

Exit status 0 only when every journey that ran passed every time.
"""
import argparse
import os
import subprocess
import sys
import tempfile
import time

import journey as J
import lanes

HERE = os.path.dirname(os.path.abspath(__file__))

# Each is journeys/<name>.py, with `-` written `_`. A new journey is added here.
JOURNEYS = ["cli", "home-closed", "first-run", "permission", "question", "question-nomux", "connection-update", "stale-window", "older-daemon", "close-by-lead", "close-frozen", "close-keeps-sensitive", "close-programs", "close-programs-bg", "finished-work", "diff", "upgrade-safety", "child-report", "quiet-reports", "lead-report", "lead-answers", "lead-acts", "fresh-lead", "mission-grows", "mission-grows-itself",
            "demo", "auto-review", "end-background", "narrow-and-hooks", "rex-paths", "end-agent", "screens", "live-view", "live-modes", "live-modes-nomux", "live-view-rex", "live-view-resize", "setup-screens",
            "themes-cli", "help-quality", "go-to-pane",
            "end-agent-rex", "themes-rex",
            "animations",
            "proof", "review-cli", "explain", "review-window", "review-read", "review-remarks",
            "agent-registry", "launch", "mission", "one-mission", "under-way", "closed-while-alive", "mission-branch", "mission-actions", "worktrees", "prepare", "free-room", "many-worktrees", "closed-left", "close-decisions", "set-aside", "lead-sets-aside", "permission-keys", "symlink-path", "mission-dialog", "end-lead", "duplicates", "between-agents", "messages-screen", "merge-checks", "practice-merge", "practice-old-waits", "practice-stuck", "practice-share", "own-instructions", "practice-close", "practice-hand-over", "setup-ai", "setup-tui-ai", "never-trusted", "setup-read-refusal", "setup-read-refusal-nomux", "setup-end-nomux", "lead-first-turn", "lead-first-turn-nomux", "link-role", "link-role-nomux", "no-multiplexer", "no-multiplexer-rex", "multiplexer-tmux", "multiplexer-tuios", "multiplexer-herdr", "typing-first", "command-hooks", "legacy-hooks", "ignore", "sound", "waits-in-text", "cut-answer", "quiet-hours", "description", "drones", "shown", "requests-over-view", "all-tree", "tree-zoom", "tabs", "rename-lead", "to-review", "sudden-changes", "mouse-select", "mouse-multiplexers", "write-to-agent", "who-calls", "who-is-the-person", "birds", "birds-by-themselves", "resume", "clear-keeps-role", "same-name", "settings", "tune-change", "tune-cut", "tune-window", "rename-mission"]

# What nobody can do without: volee starts and updates, a decision reaches the agent, work is
# launched, seen, merged and closed, and an agent hears of the one under it.
SHORT = ["cli", "upgrade-safety", "first-run", "permission", "question", "no-multiplexer",
         "finished-work", "mission", "child-report", "close-by-lead"]


def path_of(name):
    return os.path.join(HERE, name.replace("-", "_") + ".py")


def needs_rex(name):
    """Whether a journey opens panes in Rex, as its `J.main` says."""
    with open(path_of(name), encoding="utf-8") as file:
        return "rex=True" in file.read()


def chosen(only, short, unfenced):
    """What runs, and what does not with the reason: [name], [(name, why)]."""
    if only:  # Named by the person: a Rex one refuses by itself, and says why.
        return only, []
    run, left = [], []
    for name in JOURNEYS:
        if short and name not in SHORT:
            left.append((name, "not in the short gate"))
        elif needs_rex(name) and not unfenced:
            left.append((name, "opens panes in Rex, outside the fence: VOLEE_JOURNEY_UNFENCED=1 "
                               "runs it"))
        else:
            run.append(name)
    return run, left


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    which = parser.add_mutually_exclusive_group()
    which.add_argument("--only", action="append", choices=JOURNEYS, help="run only this one")
    which.add_argument("--short", action="store_true",
                       help="only the short gate: " + ", ".join(SHORT))
    parser.add_argument("--repeat", type=int, default=1, help="run them this many times")
    parser.add_argument("--lanes", type=int, default=1, metavar="N",
                        help="play N at a time (see lanes.py); 1, one after the other, is the default")
    parser.add_argument("--volee", help="the binary under test (default: built here)")
    parser.add_argument("--model", default="haiku", help="the model of the throwaway agents")
    parser.add_argument("--keep", action="store_true", help="leave each journey running")
    args = parser.parse_args()
    if args.lanes < 1:
        parser.error("--lanes is at least 1")
    if args.lanes > 1 and args.keep:
        parser.error("--keep looks at one journey at a time: without --lanes")
    # The harness checks itself first, with no claude; and no token, no run.
    if subprocess.run([sys.executable, os.path.join(HERE, "harness_selftest.py")], check=False).returncode:
        raise SystemExit("the harness self-test failed: nothing was run")
    J.load_token()
    binary = os.path.abspath(args.volee) if args.volee else J.build()

    names, left = chosen(args.only, args.short, os.environ.get("VOLEE_JOURNEY_UNFENCED") == "1")
    if args.lanes > 1:
        def build_older():
            import stale_window  # A journey: it reads its own arguments when it is one.
            return stale_window.build_older(tempfile.mkdtemp(prefix="volee-older-"), lanes.BUILD_JOBS)
        passed = lanes.main(args.lanes, names, args.repeat, lambda name: [
            sys.executable, path_of(name), "--volee", binary, "--model", args.model],
            [path_of(name) for name in names], needs_rex, build_older)
        for name, why in left:
            print("NOT RUN {} ({})".format(name, why))
        sys.exit(0 if passed else 1)
    results, not_played = [], {}  # Neither red nor green (`J.NEITHER`), and the word for it.
    for turn in range(1, args.repeat + 1):
        for name in names:
            print("\n===== {} (run {}/{})".format(name, turn, args.repeat), flush=True)
            command = [sys.executable, path_of(name),
                       "--volee", binary, "--model", args.model]
            started = time.time()
            done = subprocess.run(command + (["--keep"] if args.keep else []), check=False)
            results.append((turn, name, done.returncode == 0, time.time() - started))
            if done.returncode in J.NEITHER:
                not_played[(turn, name)] = J.NEITHER[done.returncode]

    print("\n===== summary")
    for turn, name, passed, seconds in results:
        print("{} {} (run {}, {:.0f} s)".format(
            "PASS" if passed else not_played.get((turn, name), "FAIL"), name, turn, seconds))
    for name, why in left:
        print("NOT RUN {} ({})".format(name, why))
    sys.exit(0 if all(passed for _, _, passed, _ in results) else 1)


if __name__ == "__main__":
    main()
