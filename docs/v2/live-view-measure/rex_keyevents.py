"""The same keys as key events (block.event), which Rex encodes for the pane."""
import re, time
from rexws import *

src = open("rex_keys.py").read()
exec(src[src.index("c = Control()"):src.index('print("keyboard modes:"')])

CODES = {"enter": ("enter", 13), "escape": ("escape", 27), "backspace": ("backspace", 8), "tab": ("tab", 9),
         "left": ("arrow_left", 0), "right": ("arrow_right", 0), "up": ("arrow_up", 0), "down": ("arrow_down", 0)}


def ev(name, mods="", text=""):
    key, cp = CODES.get(name, ("key_" + name, ord(name[0])))
    for action in ("press", "release"):
        c.event("key", {"key": key, "mods": mods, "consumed_mods": "", "text": text if action == "press" else "",
                        "unshifted_codepoint": cp, "composing": False, "action": action})


c.write("\x15")
for ch in "abc":
    ev(ch, text=ch)
show("key events a b c")
ev("backspace"); show("backspace")
ev("left"); ev("x", text="x"); show("left, x")
ev("right"); ev("y", text="y"); show("right, y")
ev("up"); show("up"); ev("down"); show("down")
ev("enter", "shift"); ev("z", text="z"); show("shift+enter, z")
ev("escape"); show("escape"); ev("i", text="i"); show("i")
ev("c", "ctrl"); show("ctrl+c"); time.sleep(1.5)
for ch in "/hel":
    c.event("paste", {"text": ch}) if ch == "/" else ev(ch, text=ch)
ev("tab"); show("/hel tab"); ev("c", "ctrl"); time.sleep(1.5)
ev("tab", "shift"); show("shift+tab")
for _ in range(3):
    ev("tab", "shift"); time.sleep(0.3)
show("shift+tab x3 more")
for ch in "hi":
    ev(ch, text=ch)
ev("enter"); time.sleep(6); show("hi, enter (submits)")
c.write("Count slowly from 1 to 200, one number per line."); c.write("\r"); time.sleep(2.5)
print("status before escape:", [r["state"] for r in c.status()["records"]])
ev("escape"); time.sleep(0.4); ev("escape"); time.sleep(2)
print("after escape:", [r["state"] for r in c.status()["records"]], "|", [l for l in c.text().split("\n") if "nterrupt" in l][-1:])
c.write("say ok"); rex("send-key", "-s", c.rs, "-b", c.rb, "enter"); time.sleep(5)
print("rex send-key enter:", [l for l in c.text().split("\n") if l.startswith("❯ say ok")][:1])
