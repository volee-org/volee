"""Shift+Enter in a tmux with extended-keys off (the default): three ways."""
import runpy, subprocess, sys, time
sys.argv = [sys.argv[0], sys.argv[1]]
src = open("tmux_probe.py").read()
exec(src[:src.index("\ntry:\n")])  # the helpers only
try:
    tmux("new-session", "-d", "-s", NAME, "-x", "200", "-y", "50", "-c", CWD, "claude", "--model", "haiku")
    time.sleep(3); settle(1.5)
    print("extended-keys", tmux("show-options", "-s", "extended-keys").decode().strip())
    text("one"); tmux("send-keys", "-t", NAME, "-H", "1b", "5b", "31", "33", "3b", "32", "75"); text("two"); show("CSI 13;2u as bytes")
    text("\n"); text("three"); show("a literal LF")
finally:
    subprocess.run(T + ["kill-server"], env=ENV, capture_output=True)
