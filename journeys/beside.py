"""Parts of one journey side by side, each in a thread. Not a journey.

Most of a long journey is waiting: for a turn, for a report volee holds for a minute. Parts that
share nothing but the daemon can wait together. Each part gets the journey under a name of its
own, which starts every line it says, and `run` returns once all have ended.

A part that fails lets the others go on, so that one run says all it found. When the run is
interrupted, what the parts wait for ends at once: the cleanup must not find them at work.
"""
import json
import os
import threading
import time
import traceback

import journey as J


class Part:
    """The journey `j` as one part sees it: the same, but for what several write at once."""

    def __init__(self, j, name, lock, over):
        self._j, self._name, self._lock, self._over = j, name, lock, over

    def __getattr__(self, what):
        return getattr(self._j, what)

    def say(self, text):
        with self._lock:
            self._j.say("[{}] {}".format(self._name, text) if self._name else text)

    def check(self, what, passed, seen=""):
        with self._lock:
            return self._j.check("[{}] {}".format(self._name, what) if self._name else what,
                                 passed, seen)

    def require(self, what, passed, seen=""):
        if not self.check(what, passed, seen):
            raise J.Stop()

    def wait(self, ready, timeout, every=0.3):
        end = time.time() + timeout
        while not self._over.is_set():
            value = ready()
            if value:
                return value
            if time.time() >= end:
                return None
            self._over.wait(every)
        raise J.Stop()

    def knows(self, session_id):
        """Adds a session to those of the run. The file is replaced: `claude` reads it meanwhile."""
        with self._lock:
            self._j.ids.append(session_id)
            path = os.path.join(self._j.workdir, "allowed.json")
            J.write_text(path + ".new", json.dumps(
                {"roots": self._j.roots, "prefix": self._j.prefix, "ids": self._j.ids}))
            os.replace(path + ".new", path)


def shared_out(weights, count):
    """The parts, `weights` by name, for `count` groups: the heaviest first, each to the group
    that has the least. In a group they keep the order they were given in."""
    order = list(weights)
    groups = [[] for _ in range(max(1, min(count, len(order))))]
    for name in sorted(order, key=lambda name: -weights[name]):
        min(groups, key=lambda group: sum(weights[n] for n in group)).append(name)
    return sorted((sorted(group, key=order.index) for group in groups),
                  key=lambda group: order.index(group[0]))


def run(j, parts):
    """Runs the functions of `parts`, by name, each with its `Part`, and returns what they
    returned, by name. Raises `Stop` once all have ended when one of them stopped."""
    lock, over = threading.RLock(), threading.Event()
    results, broken = {}, []

    def play(name, part):
        mine = Part(j, name, lock, over)
        started = time.time()
        try:
            results[name] = part(mine)
        except J.Stop:
            broken.append(name)
        except Exception:  # A broken part is a failed one; the others go on.
            broken.append(name)
            with lock:
                traceback.print_exc()
            mine.check("the part runs to its end", False)
        mine.say("took {:.0f} s".format(time.time() - started))

    threads = [threading.Thread(target=play, args=item, daemon=True) for item in parts.items()]
    try:
        for thread in threads:
            thread.start()
        for thread in threads:
            while thread.is_alive():
                thread.join(0.5)
    finally:
        over.set()
        for thread in threads:
            if thread.ident:
                thread.join(150)  # Longer than what one command may take.
    if broken:
        raise J.Stop()
    return results
