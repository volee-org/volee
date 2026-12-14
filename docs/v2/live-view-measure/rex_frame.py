"""Save one rich screen of the test agent: format=vt with cursor, and Rex's own text."""
import time
import os
from rexws import *

c = Control(); c.attach()


def state():
    return [r["state"] for r in c.status()["records"]]


c.write("\x15")
c.write("Run `ls -la` then answer with: a 3x3 markdown table, one line with emoji and CJK (🚀 漢字 ✅ ⚠️), "
        "one bold word, one inline code, a short python code block, and a bullet list of 3 items.")
time.sleep(0.3); c.write("\r"); time.sleep(2)
end = time.time() + 60
while time.time() < end and "working" in state():
    time.sleep(1)
time.sleep(1)
c.write("type ahead with accents: é à ç")
time.sleep(1)
open(os.path.join(OUT, "frame.vt"), "w").write(c.screen())
open(os.path.join(OUT, "frame.txt"), "w").write(c.text())
print(c.text())
print("modes:", [m["number"] for m in c.block("modes")["modes"] if m["set"]])
print("vt tail:", repr(c.screen()[-60:]))
