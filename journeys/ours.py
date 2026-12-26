"""The only way a journey sends a signal: to a program proven to be the run's own.

The number of a process is not a process. Once a program ends, the system gives its number to
another one, and a signal sent to a number noted earlier may stop a program of the person. So a
process is kept with its number, its program and when it started, with a proof that it comes from
the run, and the three are read again right before the signal. In doubt nothing is sent, and that
is said.

    agent = ours.known(pid, j.workdir)   # None, and said, when it is not the run's
    ours.send(agent, signal.SIGTERM)     # False, and said, when it is no longer that one

A `subprocess.Popen` is given as it is: the system keeps the number of a child for as long as its
parent did not read how it ended, and `Popen` knows whether it did.
"""
import collections
import os
import re
import subprocess

Process = collections.namedtuple("Process", "pid program started")


def _ps(pid, *options):
    # The date is written the same way whatever the language of the machine.
    return subprocess.run(["ps", *options, "-p", str(pid)], capture_output=True, text=True,
                          check=False, env=dict(os.environ, LC_ALL="C")).stdout.strip()


def read(pid):
    """The process that has this number now, or None."""
    # `lstart` is five words: Sat Dec 26 23:08:11 2026.
    words = _ps(pid, "-o", "lstart=,comm=").split(None, 5)
    return Process(int(pid), words[5], " ".join(words[:5])) if len(words) == 6 else None


# Where somebody stands or stood says nothing of who started the program.
_STANDS = ("PWD", "OLDPWD", "_")
_RUNS_SCRIPTS = re.compile(r"^(bash|dash|zsh|ksh|sh)$|^python[0-9.]*$|^node$|^perl$|^ruby$", re.IGNORECASE)


def _under(value, folder):
    """Whether `value` is the path `folder`, or one below it: never a piece of a longer name."""
    if not value.startswith("/"):
        return False
    value, folder = os.path.realpath(value), os.path.realpath(folder)
    return value == folder or value.startswith(folder.rstrip("/") + "/")


def comes_from(pid, folder):
    """Whether a process is the program at the path `folder`, a program or a script below it, or
    was given that folder in its environment, as every program of a run is. One whose words or
    arguments only cite the path (an editor, `tail -f`, an agent told about it) is not. What is
    read is never printed: a token may be there."""
    if not str(folder).startswith("/"):
        return False
    command = _ps(pid, "ww", "-o", "command=")
    whole = _ps(pid, "eww", "-o", "command=")
    words = command.split()
    program = words[:1]
    if words and _RUNS_SCRIPTS.match(os.path.basename(words[0]).lstrip("-")):
        program = words[:2]
    if any(_under(word, folder) for word in program):
        return True
    if not whole.startswith(command):
        return False  # It changed in between.
    # `A=1 B=two words C=3`: a value goes on until the next name.
    given = re.split(r"(?:^|\s)([A-Za-z_][A-Za-z0-9_]*)=", whole[len(command):])[1:]
    return any(name not in _STANDS and _under(value.strip(), folder)
               for name, value in zip(given[::2], given[1::2]))


def known(pid, proof, say=print):
    """The process that has this number, once proven to be the run's: `proof` is the folder of
    the run, or the program itself (see `comes_from`), or a function of the number that says so.
    None when nothing has the number, or, and that is said, when nothing proves it."""
    pid = int(pid)
    found = read(pid) if pid > 1 else None
    if found is None:
        return None
    proven = proof(pid) if callable(proof) else bool(proof) and comes_from(pid, proof)
    # What was proven is what was read, and not what took its number in between.
    if proven and read(pid) == found:
        return found
    say("no signal will go to {} ({}): nothing proves that the run started it".format(
        pid, found.program), flush=True)
    return None


def runs(process):
    """Whether it is still there: that program, and not another with its number."""
    return process is not None and read(process.pid) == process


def _refused(process, say):
    """Why nothing may be sent to it, said, or None."""
    now = read(process.pid)
    if now == process:
        return False
    if now is not None:
        say("no signal to {}: it was {} (started {}), it is {} now (started {})".format(
            process.pid, process.program, process.started, now.program, now.started), flush=True)
    return True


def send(process, number, say=print, kill=os.kill):
    """Sends a signal to what `known` returned, or to a `Popen`. Returns whether it was sent."""
    if process is None:
        say("no signal: the process is not known", flush=True)
        return False
    if isinstance(process, subprocess.Popen):
        if process.poll() is not None:
            return False
        process.send_signal(number)
        return True
    if _refused(process, say):
        return False
    try:
        kill(process.pid, number)
    except ProcessLookupError:
        return False
    return True


def send_group(process, number, say=print, killpg=os.killpg):
    """The same for a whole group, given the process that leads it: once that one is gone the
    number of the group proves nothing, and nothing is sent. Never to the group of this run."""
    if isinstance(process, subprocess.Popen):
        if process.poll() is not None:
            return False
    elif process is None or _refused(process, say):
        return False
    try:
        if os.getpgid(process.pid) != process.pid or process.pid == os.getpgrp():
            say("no signal: {} leads no group of its own".format(process.pid), flush=True)
            return False
        killpg(process.pid, number)
    except ProcessLookupError:
        return False
    return True
