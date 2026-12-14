"""CPU of a polling loop, client side and Rex server side, 60 s per rate.

The Rex server is shared with the person's real sessions, so the first and
last windows poll nothing and give the server's background load.
"""
import os, resource, select, subprocess, time
from rexws import *

SECONDS = float(os.environ.get("SECONDS_PER_RUN", "60"))
c = Control(); c.attach()
SERVER = int(os.environ.get("REX_SERVER_PID") or
             __import__("json").loads(rex("whoami", "--json"))["pid"])


def server_cpu():
    t = subprocess.check_output(["ps", "-o", "time=", "-p", str(SERVER)]).decode().strip()
    secs = 0.0
    for part in t.split(":"):
        secs = secs * 60 + float(part)
    return secs


def client_cpu():
    a, b = resource.getrusage(resource.RUSAGE_SELF), resource.getrusage(resource.RUSAGE_CHILDREN)
    return a.ru_utime + a.ru_stime, b.ru_utime + b.ru_stime


def run(label, read, hz):
    s0, (me0, ch0), t0 = server_cpu(), client_cpu(), time.perf_counter()
    n, tick = 0, t0
    while time.perf_counter() - t0 < SECONDS:
        if read:
            read(); n += 1
            tick += 1 / hz
            time.sleep(max(0, tick - time.perf_counter()))
        else:
            time.sleep(1)
    wall = time.perf_counter() - t0
    s1, (me1, ch1) = server_cpu(), client_cpu()
    # ps itself is one of the children; it is negligible over a window.
    print(f"{label:38} {n / wall:5.1f} reads/s | client {100 * (me1 - me0 + ch1 - ch0) / wall:5.2f} % "
          f"| Rex server {100 * (s1 - s0) / wall:5.2f} %  (one core = 100 %)", flush=True)


cli = lambda: rex("capture", "-s", c.rs, "-b", c.rb, "--format=vt")
status = [r["state"] for r in c.status()["records"]]
size = c.block("size")
print("agent", status, "pane", size["columns"], "x", size["rows"], "load", os.getloadavg(), flush=True)
run("baseline, no polling", None, 0)
for hz in (5, 10, 30):
    run(f"socket, format=vt at {hz} Hz", c.screen, hz)
for hz in (5, 10, 30):
    run(f"process per call at {hz} Hz", cli, hz)
# The stream as the only signal: blocked on it, reading it, never polling.
ws, _ = c.data()


def listen(label):
    s0, (me0, _), t0 = server_cpu(), client_cpu(), time.perf_counter()
    got = 0
    while (left := SECONDS - (time.perf_counter() - t0)) > 0:
        if ws.buf or select.select([ws.s], [], [], left)[0]:
            got += len(ws.recv()[1])
    wall = time.perf_counter() - t0
    s1, (me1, _) = server_cpu(), client_cpu()
    print(f"{label:38} {got} bytes | client {100 * (me1 - me0) / wall:5.2f} % | Rex server {100 * (s1 - s0) / wall:5.2f} %", flush=True)


listen("stream held open, idle agent")
run("baseline again, stream closed" if ws.close() else "baseline again, stream closed", None, 0)
print("load", os.getloadavg())
