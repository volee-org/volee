"""Cost of one screen read: CLI process per call vs a kept control connection."""
import time, subprocess
from rexws import *

c = Control(); c.attach()
N = 200


def bench(label, f):
    ms, size = [], 0
    for _ in range(N):
        t = time.perf_counter(); out = f(); ms.append((time.perf_counter() - t) * 1000)
        size = len(out if isinstance(out, bytes) else out.encode())
    print(f"{label:34} {stats(ms)}, {size} bytes")


print("status", [r["state"] for r in c.status()["records"]], "size", c.block("size")["columns"], "x", c.block("size")["rows"])
bench("cli: rex capture --format=vt", lambda: rex("capture", "-s", c.rs, "-b", c.rb, "--format=vt"))
bench("cli: rex capture (text)", lambda: rex("capture", "-s", c.rs, "-b", c.rb))
bench("socket: format vt + cursor", c.screen)
bench("socket: format text", c.text)
bench("socket: terminal.size", lambda: str(c.block("size")))
