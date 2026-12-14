"""Scrollback in a screen read, a pane that disappears, and the mouse wheel."""
import json, select, time, subprocess
from rexws import *

c = Control(); c.attach()

print("== wheel (SGR mouse bytes written to the terminal)")
c.write("\x15")
top = lambda: [l for l in c.text().split("\n") if l.strip()][:2]
print("before:", top())
for _ in range(10):
    c.write("\x1b[<64;20;10M")
time.sleep(0.7); print("after 10 x wheel up:", top())
for _ in range(20):
    c.write("\x1b[<65;20;10M")
time.sleep(0.7); print("after 20 x wheel down:", top())

print("\n== a pane on the primary screen with 100 000 lines of history")
out = json.loads(rex("window", "new", "probe", "-s", c.rs, "--json", "--", "sh", "-c", "seq 1 100000; printf 'ready$ '; sleep 600"))
agent, c.rb = c.rb, out["block_ids"][0]
time.sleep(3)
size = c.block("size")
print("pane", size["columns"], "x", size["rows"])
for fmt in ("vt", "text"):
    t = time.perf_counter()
    try:
        r = c.block("format", format=fmt)
        print(f"format={fmt}: {len(r['content'])} bytes, {r['content'].count(chr(10))} lines, {(time.perf_counter() - t) * 1000:.0f} ms")
    except RuntimeError as e:
        print(f"format={fmt}: {str(e)[:200]} after {(time.perf_counter() - t) * 1000:.0f} ms")
    r = c.block("format", format=fmt, max_bytes=20000)
    print(f"   max_bytes=20000 gives the OLDEST part: starts {r['content'][:30]!r}, total {r.get('total')}")
t = time.perf_counter(); n = len(rex("capture", "-s", c.rs, "-b", c.rb, "--format=vt"))
print(f"rex capture --format=vt: {n} bytes, {(time.perf_counter() - t) * 1000:.0f} ms")
ws, nonce = c.data()
got, t = b"", time.perf_counter()
while ws.buf or select.select([ws.s], [], [], 0.5)[0]:
    got += ws.recv()[1]
print(f"data stream snapshot of the same pane: {len(got)} bytes in {(time.perf_counter() - t - 0.5) * 1000:.0f} ms")

print("\n== the pane closes under a reader")
rex("block", "close", c.rb, "-s", c.rs)
try:
    while True:
        if not (ws.buf or select.select([ws.s], [], [], 3)[0]):
            print("stream: silent"); break
        ws.recv()
except EOFError as e:
    print("stream:", e)
for label, f in [("format", c.screen), ("write", lambda: c.write("x"))]:
    try:
        f(); print(label, "answered")
    except RuntimeError as e:
        print(label, "->", str(e)[:200])
c.rb = agent
c.rs = "session:00000000-0000-0000-0000-000000000000"
try:
    c.screen()
except RuntimeError as e:
    print("unknown session ->", str(e)[:200])
