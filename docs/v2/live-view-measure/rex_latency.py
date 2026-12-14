"""Key to visible change in a screen read, on an idle Claude Code input box."""
import random, re, select, time
from rexws import *

N = 60
c = Control(); c.attach()
ws, _ = c.data()


def drain_stream():
    while ws.buf or select.select([ws.s], [], [], 0)[0]:
        ws.recv()


def box_line(screen):
    return [l for l in screen.split("\n") if l.startswith("❯")][-1].rstrip()


def cli_screen():
    return rex("capture", "-s", c.rs, "-b", c.rb).decode()


def cli_send(ch):
    rex("send-key", "-s", c.rs, "-b", c.rb, ch) if ch == "backspace" else rex("send", "-s", c.rs, "-b", c.rb, ch)


def sock_send(ch):
    c.write("\x7f" if ch == "backspace" else ch)


def key_event(ch):
    bs = ch == "backspace"
    for action in ("press", "release"):
        c.event("key", {"key": "backspace" if bs else "key_a", "mods": "", "consumed_mods": "",
                        "text": "" if bs else "a", "unshifted_codepoint": 8 if bs else 97,
                        "composing": False, "action": action})


def run(label, send, read, wait_stream=False, hz=None):
    ms, reads, first_byte = [], [], []
    for i in range(N):
        if i % 20 == 0:
            print("  .", label, i, flush=True)
        ch = "backspace" if i % 2 else "a"
        time.sleep(random.uniform(0.15, 0.3))
        before = box_line(read())
        drain_stream()
        t = time.perf_counter()
        send(ch)
        n, tick, seen = 0, t, False
        while True:
            if wait_stream:
                if not (ws.buf or select.select([ws.s], [], [], 2)[0]):
                    raise SystemExit("no stream data for 2 s")
                ws.recv()
                if not seen:
                    first_byte.append((time.perf_counter() - t) * 1000); seen = True
            if hz:
                tick += 1 / hz
                time.sleep(max(0, tick - time.perf_counter()))
            n += 1
            if box_line(read()) != before:
                break
            if time.perf_counter() - t > 3:
                raise SystemExit(f"{label}: key not visible after 3 s: {before!r}")
        ms.append((time.perf_counter() - t) * 1000); reads.append(n)
    extra = f", first stream byte p50 {pct(first_byte, 50):.1f} p95 {pct(first_byte, 95):.1f} ms" if first_byte else ""
    print(f"{label:46} {stats(ms)}, {sum(reads) / N:.1f} reads/key{extra}")


c.write("\x15")  # ctrl+u: empty the input line
run("process per call: rex send + rex capture", cli_send, cli_screen)
run("socket: write, read in a tight loop", sock_send, c.text)
run("socket: write, read when the stream speaks", sock_send, c.screen, wait_stream=True)
run("socket: block.event key, read when stream speaks", key_event, c.screen, wait_stream=True)
for hz in (5, 10, 30):
    run(f"socket: write, poll at {hz} Hz", sock_send, c.text, hz=hz)
