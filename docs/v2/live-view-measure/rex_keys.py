"""Send each key to the real Claude Code and show what it did with it."""
import re, sys, time
from rexws import *

c = Control(); c.attach()


def settle(quiet=0.4, limit=8):
    last, t, end = None, time.time(), time.time() + limit
    while time.time() < end:
        s = c.text()
        if s != last:
            last, t = s, time.time()
        elif time.time() - t >= quiet:
            break
        time.sleep(0.05)
    return last


def box():
    """The input box and what is under it."""
    lines = settle().rstrip("\n").split("\n")
    rules = [i for i, l in enumerate(lines) if l.startswith("────")]
    lo = rules[-2] if len(rules) >= 2 else max(0, len(lines) - 8)
    return "\n".join("    | " + l.rstrip()[:110] for l in lines[lo + 1:] if l.strip() and not l.startswith("────")
                     and "ctx |" not in l and "Haiku 5.5.medium" not in l)


CUP = re.compile("\x1b\\[([0-9;]*)H")


def show(label):
    b = box()
    cur = CUP.findall(c.screen())[-1:]
    print(f"--- {label}\n{b}\n    cursor {cur}")


def key(*k):
    rex("send-key", "-s", c.rs, "-b", c.rb, *k)


def text(s):
    rex("send", "-s", c.rs, "-b", c.rb, s)


print("keyboard modes:", re.findall(r"\x1b\[[>=<?][0-9;]*[umhl]", c.block("format", format="vt", extra_keyboard=True,
      extra_kitty_keyboard=True, extra_modes=True)["content"]))
show("start")
text("alpha beta"); show("rex send 'alpha beta'")
key("backspace"); show("send-key backspace")
key("left", "left", "left"); text("X"); show("send-key left x3, then X")
key("right", "right", "right"); text("Y"); show("send-key right x3, then Y")
key("up"); show("send-key up")
key("down"); show("send-key down")
key("escape"); show("send-key escape (vim: NORMAL expected)")
key("i"); show("send-key i")
key("ctrl+c"); show("send-key ctrl+c (input cleared expected)")
text("/hel"); show("rex send '/hel'")
key("tab"); show("send-key tab (completion expected)")
key("ctrl+c"); show("ctrl+c")
time.sleep(1.5)
key("shift+tab"); show("send-key shift+tab (next permission mode)")
key("shift+tab"); show("send-key shift+tab")
key("shift+tab"); show("send-key shift+tab")
key("shift+tab"); show("send-key shift+tab")
text("one"); key("shift+enter"); text("two"); show("send one, shift+enter, two")
key("ctrl+c"); time.sleep(1.5)
text("aa\nbb\ncc"); show("rex send of 'aa\\nbb\\ncc' (raw newlines)")
key("ctrl+c"); time.sleep(1.5)
text("aa\rbb"); show("rex send of 'aa\\rbb' (raw CR)")
key("ctrl+c"); time.sleep(1.5)
c.event("paste", {"text": "line one\nline two\nline three"}); show("block.event paste, 3 lines")
