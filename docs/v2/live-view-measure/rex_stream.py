"""The byte stream as a change signal: silence when idle, traffic while Claude answers."""
import select, sys, time, re
from rexws import *

c = Control(); c.attach()
ws, nonce = c.data()


def drain(seconds):
    got, t0, stamps = b"", time.perf_counter(), []
    while (left := seconds - (time.perf_counter() - t0)) > 0:
        if ws.buf or select.select([ws.s], [], [], left)[0]:
            d = ws.recv()[1]
            got += d
            stamps.append((time.perf_counter() - t0, len(d)))
    return got, stamps


drain(1.0)  # snapshot
got, stamps = drain(20.0)
print(f"idle 20 s: {len(got)} bytes in {len(stamps)} messages")
c.write("Write a 300 word story about a lighthouse, in English.")
time.sleep(0.3); drain(0.5)
c.write("\r")
got, stamps = drain(12.0)
busy = [t for t, _ in stamps]
if busy:
    span = busy[-1] - busy[0]
    gaps = [b - a for a, b in zip(busy, busy[1:])]
    print(f"answer: {len(got)} bytes, {len(stamps)} messages over {span:.1f} s "
          f"({len(stamps) / span:.1f}/s), median gap {pct(gaps, 50) * 1000:.0f} ms")
    frames = got.count(b"\x1b[?2026h")
    print(f"synchronized-output frames (?2026h): {frames}")
    print("sample", got[:200])
print("modes while answering / events on the control connection:", sorted({e[1]['payload']['event']['type'] for e in c.events if e[1]['type'] == 'session_event'}))
for _, e in c.events:
    if e["type"] == "session_event" and e["payload"]["event"]["type"] == "block_event":
        print("  block_event", e["payload"]["event"]["payload"].get("name"), end="")
print()
