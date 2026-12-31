"""Stale window: an interface left open while volee is updated says so, and stays open.

A person opens `volee` and leaves the window for days. Meanwhile volee is updated: the
installed program, then the daemon. The window keeps the code of the day it started, so it
must say so: a `STALE` line naming its own version and the new one, and that to do is to
quit (`q`) and run `volee` again. It must never close or restart itself, and it must find out
by itself (it looks about every 30 s), not only when it starts.

Two real builds. The older one is a copy of this tree with a lower version (built once in
`$TMPDIR/volee-journeys-older-target`, which later runs reuse), or the binary named by
`VOLEE_JOURNEY_OLDER`. The newer one is the build under test. The "installed" program is a
file of the run, which the run's `volee` command runs: first the older build, then replaced
by the newer one (as an installer does), then the daemon is restarted on it. Only the run's
own daemon, files and tmux are used; no agent, no sandbox, no model.

    python3 journeys/stale_window.py
    VOLEE_JOURNEY_OLDER=<binary> python3 journeys/stale_window.py --volee <newer binary>

`VOLEE_JOURNEY_CAPTURES=<folder>` keeps the three screens of the warning.
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile

import common as C
import fence
import journey as J

# The interface looks at the versions about every 30 s.
LOOK = 45
SIZES = [(80, 24), (100, 30), (190, 50)]


def version_of(binary):
    done = subprocess.run([binary, "--version"], capture_output=True, text=True, check=False)
    found = re.match(r"volee\S*\s+(\S+(?: \([0-9a-f]+\))?)", done.stdout.strip())
    return found.group(1) if found else None


def build_older(workdir, jobs=None):
    """A copy of this tree with the version lowered, built in a cache that later runs reuse. With
    `jobs`, by that many compilers at once: for a build made while journeys play."""
    given = os.environ.get("VOLEE_JOURNEY_OLDER")
    if given:
        return os.path.abspath(given)
    source = os.path.join(workdir, "older-source")
    listed = subprocess.run(["git", "-C", J.REPOSITORY, "ls-files", "-co", "--exclude-standard", "-z"],
                            capture_output=True, check=True).stdout.split(b"\0")
    for name in filter(None, (item.decode() for item in listed)):
        origin = os.path.join(J.REPOSITORY, name)
        if os.path.isfile(origin):
            os.makedirs(os.path.dirname(os.path.join(source, name)), exist_ok=True)
            shutil.copy2(origin, os.path.join(source, name))
    manifest = os.path.join(source, "Cargo.toml")
    text = J.read_text(manifest)
    # The package version and the versions the crates ask of each other.
    current = re.search(r'(?m)^version = "([0-9.]+)"', text).group(1)
    lowered = "".join(line.replace('"{}"'.format(current), '"0.0.1"')
                      if line.startswith("version") or "path =" in line else line  # Not a crate of somebody.
                      for line in text.splitlines(True))
    J.write_text(manifest, lowered)
    target = os.path.join(tempfile.gettempdir(), "volee-journeys-older-target")
    env = dict(J.cargo_path(J.clean_environment()), CARGO_TARGET_DIR=target)
    done = subprocess.run(["cargo", "build", "--release", "-p", "volee-cli"] + (["-j", str(jobs)] if jobs else []),
                          cwd=source, env=env, check=False)
    if done.returncode != 0:
        raise SystemExit("cargo build of the older copy failed")
    return os.path.join(target, "release", "volee")


def older_first():
    """Outside the fence, where the sources and cargo can be read: the older volee, when none was
    given."""
    if not fence.inside() and not os.environ.get("VOLEE_JOURNEY_OLDER") and not {"-h", "--help"} & set(sys.argv):
        os.environ["VOLEE_JOURNEY_OLDER"] = build_older(tempfile.mkdtemp(prefix="volee-older-"))
        J.PROTECTED.readable.append(os.path.realpath(os.environ["VOLEE_JOURNEY_OLDER"]))


def install(source, path):
    """What an installer does: the new file replaces the old one in one step."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    staged = path + ".new"
    shutil.copy2(source, staged)
    os.replace(staged, path)


def keep(name, screen):
    folder = os.environ.get("VOLEE_JOURNEY_CAPTURES")
    if folder:
        os.makedirs(folder, exist_ok=True)
        J.write_text(os.path.join(folder, name),
                     "\n".join(line.rstrip() for line in screen.splitlines()).rstrip() + "\n")


def resize(j, ui, columns, rows):
    j.tmux("resize-window", "-t", ui.window, "-x", str(columns), "-y", str(rows))


def run(j):
    newer = j.binary
    older = build_older(j.workdir)
    old_version, new_version = version_of(older), version_of(newer)
    j.require("the two builds have versions that differ",
              old_version and new_version and old_version != new_version,
              "{} / {}".format(old_version, new_version))
    old_number, new_number = old_version.split()[0], new_version.split()[0]

    # The installed program is a file of the run, first the older build.
    installed = os.path.join(j.workdir, "install", "volee")
    install(older, installed)
    j.binary = installed
    j.guard.own = installed
    j._write_wrapper()
    j.require("the daemon starts on the older build", j.start_daemon())

    ui = j.interface(cols=80, rows=24)
    j.require("the window opens on the older build", C.joined(ui), ui.screen()[-300:])
    j.check("an up to date window says nothing", ui.lacks("STALE", timeout=8))

    # The installed program moves on; the daemon still runs the older build.
    install(newer, installed)
    j.require("after the installed program is replaced, the window warns by itself, "
              "within its look period",
              ui.sees("STALE", timeout=LOOK), ui.screen()[:600])
    for columns, rows in SIZES:
        resize(j, ui, columns, rows)
        j.require("at {}x{} the warning names this window and the new version".format(columns, rows),
                  ui.sees("STALE", old_number, new_number, timeout=15), ui.screen()[:400])
        j.check("at {}x{} it says to quit and run volee again".format(columns, rows),
                ui.sees("volee again") and ("(q)" in ui.screen() or "Press q" in ui.screen()))
        j.check("at {}x{} nothing is cut: no line is wider than the window".format(columns, rows),
                all(len(line) <= columns for line in ui.screen().splitlines()))
        keep("stale-installed-{}x{}.txt".format(columns, rows), ui.screen())
    j.check("the window is still open, not closed nor restarted", ui.lacks("volee-ended", timeout=3)
            and "STALE" in ui.screen())
    resize(j, ui, 100, 30)

    # Then the daemon is restarted on the new build: the line names it too.
    j.require("the daemon stops", j.stop_daemon())
    j.require("and starts again, on the installed (newer) program", j.start_daemon())
    j.check("the daemon is the newer build", new_number in j.volee("daemon", "status").stdout)
    j.check("the line names the installed and the daemon's versions after a look",
            ui.sees("STALE", "installed " + new_number, "daemon " + new_number, timeout=LOOK),
            ui.screen()[:400])
    j.check("the window is still open and working", ui.lacks("volee-ended", timeout=3)
            and "STALE" in ui.screen())

    # The person does what it says.
    j.check("q quits", C.quits(ui))
    fresh = j.interface(cols=100, rows=30)
    j.require("a new window opens on the new build", C.joined(fresh), fresh.screen()[-300:])
    j.check("and it does not warn", fresh.lacks("STALE", timeout=LOOK // 3))
    C.quits(fresh)


if __name__ == "__main__":
    older_first()
    J.main("stale-window", run, description=__doc__)
