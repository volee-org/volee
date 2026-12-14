"""One Escape (as a key event) interrupts a running turn."""
import time
from rexws import *

c = Control(); c.attach()
state = lambda: [r["state"] for r in c.status()["records"]]
c.write("i"); time.sleep(0.3); c.write("\x15"); c.write("Write a 3000 word essay about lighthouses."); time.sleep(0.3); c.write("\r")
time.sleep(4)
print("before:", state())
t = time.time()
for action in ("press", "release"):
    c.event("key", {"key": "escape", "mods": "", "consumed_mods": "", "text": "", "unshifted_codepoint": 27,
                    "composing": False, "action": action})
time.sleep(3)
print("3 s after one escape:", state())
print("\n".join(l[:120] for l in c.text().split("\n") if l.strip())[-700:])
