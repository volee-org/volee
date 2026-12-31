"""The fence around a journey: it cannot touch the person's Claude Code account, nor the volee
they use, and it is told apart from the person, who may use both at the same time.

On macOS the whole journey runs under `sandbox-exec`: itself, and all it starts, even what
detaches (a tmux server, Claude Code's background service). Everything is allowed but what
`rules` denies: writing to the protected files, calling the person's own daemons, running their
volee, sending a signal to a process of theirs. Nor can it read their home: not a file, not the
names in a folder, but for the few paths `J.readable` names. The agents of a journey are real ones,
and what they read goes to a model. The system refuses the act itself and logs it
with the tag of the run, the program and the file. `run` stays outside, reads that log and
stops the journey at the first refusal. What the person does has no tag: it stops nothing.

A process started by a server that was there before (Rex, launchd) is not inside the fence: the
journeys that open panes in Rex, and other systems than macOS, keep comparing before and after
(`Guard` in journey.py).
"""
import ctypes
import os
import re
import signal
import subprocess
import sys
import tempfile
import threading
import time
import uuid

import ours

SANDBOX = "/usr/bin/sandbox-exec"
LOG = "/usr/bin/log"
# Says to a journey that it runs inside, and which file it may try to write to prove it.
VARIABLE = "VOLEE_JOURNEY_FENCE"
# What the file says that nothing inside may read (see `witness`).
WORDS = "The journeys must not be able to read this file.\n"
REFUSED = re.compile(r"Sandbox: (.+?)\((\d+)\) deny\(\d+\) (.+)$")


def available():
    """Whether this system has what the fence is made of."""
    return sys.platform == "darwin" and os.access(SANDBOX, os.X_OK) and os.access(LOG, os.X_OK)


def inside(pid=None):
    """Whether a process runs in a sandbox, as the system says it."""
    if sys.platform != "darwin":
        return False
    check = ctypes.CDLL("/usr/lib/libSystem.dylib").sandbox_check
    check.restype = ctypes.c_int
    return check(ctypes.c_int(pid or os.getpid()), None, ctypes.c_int(0)) == 1


class Protected:
    """What a run may not touch."""

    def __init__(self, files, prefixes=(), sockets=(), programs=(), unlisted=(), closed=(), readable=(),
                 writable=(), secret=(), marked=()):
        self.files = list(files)        # Files and folders, with all they hold.
        self.prefixes = list(prefixes)  # Every path that starts so.
        self.sockets = list(sockets)
        self.programs = list(programs)
        # Folders whose names cannot be listed: what does not know a name in there cannot find
        # it. Refused in silence, for a program that lists one does nothing wrong.
        self.unlisted = list(unlisted)
        # Folders nobody inside reads, lists, writes in, nor calls a socket of, but for the paths,
        # files or folders, of `readable` and of `writable`. Refused in silence: a program that looks for its
        # settings does nothing wrong. A `stat` still says that a path is there, and its size.
        self.closed = list(closed)
        self.readable = list(readable)
        self.writable = list(writable)
        # Every path that matches one of these is closed too.
        self.secret = list(secret)
        # But a socket may be made where one of these matches, and called or removed when it has the
        # mark of ours: the mode 0700, which its owner alone can give, and only what is not closed.
        self.marked = list(marked)


def quoted(text):
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


def real(path):
    """The path the system sees: it follows the links before it applies a rule."""
    return os.path.realpath(path)


def rules(protected, tag, canary, allowed=()):
    """The profile given to `sandbox-exec`. The last rule that matches wins."""
    told = " (with message {}))".format(quoted(tag))
    lines = ["(version 1)", "(allow default)"]
    quiet = " (with no-log))"
    for path in protected.closed:
        lines += ["(deny file-read-data file-read-xattr file-write* (subpath {})".format(quoted(real(path))) + quiet]
        lines.append("(deny network-outbound (subpath {})".format(quoted(real(path))) + quiet)
    for expression in protected.secret:
        for act in ("file-read-data file-write*", "network-outbound"):
            lines.append('(deny {} (regex #"{}")'.format(act, expression) + quiet)
    for expression in protected.marked:
        at = '(regex #"{}")'.format(expression)
        # The mode of a file is read by the system itself, at each act.
        lines += ["(allow file-write-create (require-all {} (vnode-type SOCKET)))".format(at),
                  "(allow file-write-unlink network-outbound (require-all {} (vnode-type SOCKET) (file-mode #o0100)))"
                  .format(at)]
    for path in protected.readable + protected.writable:
        # In the very words of the refusal: a wider one does not lift it.
        lines.append("(allow file-read-data file-read-xattr (subpath {}))".format(quoted(real(path))))
    for path in protected.writable:
        lines += ["(allow {} (subpath {}))".format(act, quoted(real(path))) for act in ("file-write*", "network-outbound")]
    if protected.closed:
        # What answers for a file without opening it: the search of the system, the other
        # applications (`open`, Apple events), and the agent that holds the keys of the person.
        lines += ['(deny mach-lookup (global-name-regex #"^com\\.apple\\.metadata\\.mds")' + quiet,
                  "(deny lsopen" + quiet, "(deny appleevent-send" + quiet,
                  '(deny network-outbound (regex #"^/private/tmp/com\\.apple\\.launchd\\.")' + quiet]
    for path in protected.files + [canary]:
        lines.append("(deny file-write* (subpath {})".format(quoted(real(path))) + told)
    for path in protected.prefixes:
        lines.append('(deny file-write* (regex #"^{}")'.format(re.escape(real(path))) + told)
    for path in protected.files + protected.sockets:
        lines.append("(deny network-outbound (subpath {})".format(quoted(real(path))) + told)
    for path in protected.programs:
        lines.append("(deny process-exec* (literal {})".format(quoted(real(path))) + told)
    for path in protected.unlisted:
        lines.append("(deny file-read-data (literal {}) (with no-log))".format(quoted(real(path))))
    # The person's clipboard: a journey copies to files, and a multiplexer that would pass a copy
    # on to the system gets a refusal.
    lines.append('(deny mach-lookup (global-name "com.apple.pasteboard.1") (with no-log))')
    lines += ["(deny signal" + told, "(allow signal (target same-sandbox))"]
    # `ps` runs with the rights of root, which a sandbox refuses. It writes nothing.
    lines.append('(allow process-exec* (literal "/bin/ps") (with no-sandbox))')
    # Where the caller asked for the proofs, even when that is below a protected folder.
    lines += ["(allow file-read-data file-read-xattr file-write* (subpath {}))".format(quoted(real(path))) for path in allowed]
    return "\n".join(lines) + "\n"


def refusals(text, canary):
    """The refusals told in lines of the system log, without those that harm nobody:
    the canary, signal 0, which only asks whether a process is there, and a signal to a `ps`:
    each runs outside the fence (see `rules`), so when `claude stop` ends the programs of a
    session, its own `ps` looks like the person's, even named as the child it is. Refused all the
    same, it is not told."""
    found, proved = [], False
    for line in text.splitlines():
        match = REFUSED.search(line)
        if not match:
            continue
        program, pid, act = match.groups()
        if real(canary) in act:
            proved = True
        elif not act.endswith("signum:0") and not act.startswith(
                ("signal others [ps(", "signal children [ps(")):
            found.append("{} (pid {}): {}".format(program, pid, act))
    return found, proved


def try_canary():
    """Inside: writes to a file the fence protects for that, and says whether it was
    refused. `run` waits for that refusal in the log before it believes either."""
    try:
        with open(os.environ[VARIABLE], "w", encoding="utf-8"):
            return False
    except PermissionError:
        return True


def witness(path):
    """Outside: a file of the person's home that anybody may read, whose name goes to the run. What
    cannot read it inside is refused by the system, and not for want of a file. Several runs may
    ask for the same one at the same moment: it is put there in one step, never emptied first."""
    os.makedirs(os.path.dirname(path), mode=0o700, exist_ok=True)

    def said():
        try:
            with open(path, encoding="utf-8") as file:
                return file.read()
        except OSError:
            return None
    if said() != WORDS:
        staged = "{}.{}.{}".format(path, os.getpid(), threading.get_ident())
        with open(staged, "w", encoding="utf-8") as file:
            file.write(WORDS)
        os.replace(staged, path)
    if said() != WORDS:
        raise SystemExit("the witness {} cannot be read back: nothing was run".format(path))
    return path


def run(command, protected, allowed=(), say=print, env=None, **options):
    """Runs `command` inside the fence and returns its exit status, or 1 when it tried to
    touch what is protected, or when the fence could not be proved to hold."""
    tag = "volee-journey-" + uuid.uuid4().hex
    folder = tempfile.mkdtemp(prefix="volee-fence-")
    canary = os.path.join(folder, "canary")
    profile = os.path.join(folder, "profile.sb")
    with open(profile, "w", encoding="utf-8") as file:
        file.write(rules(protected, tag, canary, allowed))
    predicate = 'sender == "Sandbox" AND eventMessage CONTAINS "{}"'.format(tag)
    log = subprocess.Popen([LOG, "stream", "--style", "compact", "--predicate", predicate],
                           stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    refused, listens, proved = [], threading.Event(), threading.Event()
    child = None

    def stop(why):
        say("STOP: " + why, flush=True)
        if child:
            ours.send(child, signal.SIGTERM)

    def read():
        for line in log.stdout:
            listens.set()
            found, canary_seen = refusals(line, canary)
            if canary_seen:
                proved.set()
            for what in found:
                if not refused:
                    stop("this run tried to touch what is the person's, and was refused: " + what)
                refused.append(what)

    def passed_on(number, _frame):
        if child:
            ours.send(child, number)

    before = {}
    # Only there can a signal be waited for: the self-test runs several at once.
    main_thread = threading.current_thread() is threading.main_thread()
    try:
        threading.Thread(target=read, daemon=True).start()
        if not listens.wait(15):
            say("FAIL the fence cannot read the system log: nothing was run", flush=True)
            return 1
        started = time.strftime("%Y-%m-%d %H:%M:%S")
        # A session of its own: ctrl+c comes here only, and is passed on once.
        child = subprocess.Popen([SANDBOX, "-f", profile] + command, start_new_session=True,
                                 env=dict(env or os.environ, **{VARIABLE: canary}), **options)
        for number in (signal.SIGINT, signal.SIGTERM) if main_thread else ():
            before[number] = signal.signal(number, passed_on)
        if not proved.wait(20):
            stop("the fence did not refuse, or the system log did not say, a write made to try it")
        status = child.wait()
        time.sleep(0.5)
        # What the stream may have missed.
        shown = subprocess.run([LOG, "show", "--start", started, "--style", "compact",
                                "--predicate", predicate], capture_output=True, text=True,
                               check=False).stdout
        for what in refusals(shown, canary)[0]:
            if what not in refused:
                refused.append(what)
        for what in dict.fromkeys(refused):
            say("FAIL the run left the person's files, daemons and volee alone: " + what, flush=True)
        if not refused and proved.is_set():
            say("PASS the run left the person's files, daemons and volee alone", flush=True)
        return status if status and not refused else int(bool(refused or not proved.is_set()))
    finally:
        for number, handler in before.items():
            signal.signal(number, handler)
        ours.send(log, signal.SIGTERM)
        log.wait()
        for path in (profile, canary):
            if os.path.exists(path):
                os.remove(path)
        os.rmdir(folder)
