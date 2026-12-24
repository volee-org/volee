"""Runs the journeys, one after the other, on one build of volee.

    python3 journeys/run.py                      every journey
    python3 journeys/run.py --only permission    some of them (repeatable)
    python3 journeys/run.py --repeat 3           three times in a row
    python3 journeys/run.py --volee target/release/volee

Exit status 0 only when every journey passed every time.
"""
import argparse
import os
import subprocess
import sys
import time

import journey as J

HERE = os.path.dirname(os.path.abspath(__file__))

# Each is journeys/<name>.py, with `-` written `_`. A new journey is added here.
JOURNEYS = ["cli", "first-run", "permission", "question", "question-nomux", "connection-update", "stale-window", "close-by-lead", "close-frozen", "close-keeps-sensitive", "close-programs", "close-programs-bg", "finished-work", "upgrade-safety", "child-report", "lead-report", "lead-answers", "lead-acts",
            "demo", "auto-review", "end-background", "narrow-and-hooks", "rex-paths", "end-agent", "screens", "live-view", "live-view-rex", "live-view-resize", "setup-screens",
            "themes-cli", "help-quality", "go-to-pane",
            "end-agent-rex", "themes-rex",
            "animations",
            "agent-registry", "launch", "mission", "worktrees", "permission-keys", "symlink-path", "mission-dialog", "end-lead", "duplicates", "setup-ai", "setup-tui-ai", "setup-read-refusal", "setup-read-refusal-nomux", "setup-end-nomux", "lead-first-turn", "lead-first-turn-nomux", "link-role", "link-role-nomux", "no-multiplexer", "no-multiplexer-rex", "multiplexer-tmux", "multiplexer-tuios", "multiplexer-herdr", "typing-first", "command-hooks", "legacy-hooks", "ignore", "sound", "description", "drones"]


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--only", action="append", choices=JOURNEYS, help="run only this one")
    parser.add_argument("--repeat", type=int, default=1, help="run them this many times")
    parser.add_argument("--volee", help="the binary under test (default: built here)")
    parser.add_argument("--model", default="haiku", help="the model of the throwaway agents")
    parser.add_argument("--keep", action="store_true", help="leave each journey running")
    args = parser.parse_args()
    # The harness checks itself first, with no claude; and no token, no run.
    if subprocess.run([sys.executable, os.path.join(HERE, "harness_selftest.py")], check=False).returncode:
        raise SystemExit("the harness self-test failed: nothing was run")
    J.load_token()
    binary = os.path.abspath(args.volee) if args.volee else J.build()

    results = []
    for turn in range(1, args.repeat + 1):
        for name in args.only or JOURNEYS:
            print("\n===== {} (run {}/{})".format(name, turn, args.repeat), flush=True)
            command = [sys.executable, os.path.join(HERE, name.replace("-", "_") + ".py"),
                       "--volee", binary, "--model", args.model]
            started = time.time()
            done = subprocess.run(command + (["--keep"] if args.keep else []), check=False)
            results.append((turn, name, done.returncode == 0, time.time() - started))

    print("\n===== summary")
    for turn, name, passed, seconds in results:
        print("{} {} (run {}, {:.0f} s)".format("PASS" if passed else "FAIL", name, turn, seconds))
    sys.exit(0 if all(passed for _, _, passed, _ in results) else 1)


if __name__ == "__main__":
    main()
