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


def told(pid):
    """The command line of a process and its environment. Never printed: a token may be there."""
    return _ps(pid, "eww", "-o", "command=")


def known(pid, proof, say=print):
    """The process that has this number, once proven to be the run's: `proof` is in its command
    line or its environment (the folder of the run), or is a function of the number that says so.
    None when nothing has the number, or, and that is said, when nothing proves it."""
    pid = int(pid)
    found = read(pid) if pid > 1 else None
    if found is None:
        return None
    proven = proof(pid) if callable(proof) else bool(proof) and proof in told(pid)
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
