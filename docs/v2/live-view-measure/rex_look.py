"""One look at the test pane: status, what format=vt contains, the byte stream."""
import json, re, select, time
import os
from rexws import *

c = Control(); c.attach()
print("welcome", c.welcome.get("api_revision"), c.welcome["limits"])
print("status", c.status())
print(c.text())
vt = c.screen().encode()
open(os.path.join(OUT, "frame.vt"), "wb").write(vt)
print("vt bytes", len(vt), "lines", vt.count(b"\n"))
print("csi finals", sorted({m[-1:] for m in re.findall(rb"\x1b\[[0-9;:?]*[a-zA-Z]", vt)}))
print("sgr sample", sorted({m for m in re.findall(rb"\x1b\[([0-9;:]*)m", vt)})[:20])
print("tail", vt[-200:])
ws, nonce = c.data()
chunks, t0 = b"", time.time()
while time.time() - t0 < 1.0:
    if ws.buf or select.select([ws.s], [], [], 0.1)[0]:
        chunks += ws.recv()[1]
open(os.path.join(OUT, "stream.bin"), "wb").write(chunks)
print("snapshot bytes", len(chunks), "nonce", nonce)
print("head", chunks[:96])
print("apc", [m[:200] for m in re.findall(rb"\x1b_rex1;\d+;(.*?)\x1b\\", chunks, re.S)])
print("size after", c.block("size"))
