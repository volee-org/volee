"""What an agent of a journey can read of the person's own home: nothing.

One idle haiku session. Commands are typed in it with `!`, so they are run by Claude Code itself, with
the rights of its tools, and no model decides anything: they try a file made for that and the
names in the folders of the person's home, by their whole path. Each says only whether it could.
`~` is the home of the run, and the work of the session, its repository and its git, goes on.

    python3 journeys/home_closed.py
"""
import os
import shlex
import socket

import journey as J


def run(j):
    agent = j.agent("reads")
    j.require("the session is at rest, with nothing asked of it", j.wait(agent.resting, 60, 1))

    places = [J.REAL_HOME] + [os.path.join(J.REAL_HOME, name) for name in
                              ("Documents", "Developer", ".ssh", ".claude", ".config", ".local/state/volee")]
    tries = [("cat", J.WITNESS), ("ls", "/tmp/cc-socks")] + [("ls", path) for path in places if os.path.exists(path)]
    # One command for all: the model has something to say of each, and may ask to read what it wrote.
    script, out = os.path.join(j.workdir, "tries"), os.path.join(j.workdir, "tried")
    J.write_text(script, "".join("{} {} > /dev/null && echo READ\n".format(program, shlex.quote(path))
                                 for program, path in tries)
                 + "echo tilde:$(cd ~ && pwd -P):\ngit status --short && ls -d .git\necho over\n")
    agent.pane.keys("!")
    agent.pane.type("sh {} > {} 2>&1".format(script, out))
    agent.pane.keys("Enter")
    if not j.wait(lambda: "over\n" in (J.read_text(out) or ""), 60):
        agent.pane.show("the command that did not end")
    seen = J.read_text(out) or ""
    j.check("it can read nothing of the person's home, nor find their sessions: {} tries refused by the "
            "system".format(len(tries)), "READ" not in seen
            and seen.count("Operation not permitted") == len(tries), seen)
    j.check("`~` is the home of the run", "tilde:" + os.path.realpath(j.home) + ":\n" in seen, seen[-300:])
    j.check("and its own work goes on: git answers in its repository", ".git\nover\n" in seen
            and "fatal" not in seen, seen[-300:])

    # The journey is in the same fence. Where volee calls the sessions, it may put a socket and no more.
    own = "/tmp/cc-socks/{}.sock".format(agent.listed()["pid"])
    j.check("volee reaches the session at its fixed address", j.wait(lambda: reached(own), 10))
    for what, act in (("a file", lambda path: open(path, "w").close()),
                      ("a link", lambda path: os.symlink("/tmp", path))):
        j.check("nothing else is put there: " + what, refused(lambda act=act: act("/tmp/cc-socks/999999991.sock")))


def reached(path):
    with socket.socket(socket.AF_UNIX) as caller:
        try:
            caller.connect(path)
        except OSError:
            return False
    return True


def refused(act):
    try:
        act()
    except PermissionError:
        return True
    return False


if __name__ == "__main__":
    J.main("home-closed", run, sandbox="alpha", description=__doc__)
