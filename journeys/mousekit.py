"""The mouse of a person, as the terminal sends it: SGR reports, one per event, written to a
window of the journey's tmux as they are. Not a journey."""
import time
import unicodedata

CTRL = 16


def send(pane, text):
    pane.journey.tmux("send-keys", "-t", pane.window, "-H", *["{:02x}".format(b) for b in text.encode()])


def report(button, at, up=False):
    return "\x1b[<{};{};{}{}".format(button, at[0] + 1, at[1] + 1, "m" if up else "M")


def press(pane, at, button=0):
    send(pane, report(button, at))


def move(pane, to):
    send(pane, report(32, to))


def release(pane, at):
    send(pane, report(0, at, up=True))


def drag(pane, start, end):
    """Presses, moves in three steps, releases."""
    press(pane, start)
    for step in (1, 2, 3):
        move(pane, tuple(a + (b - a) * step // 3 for a, b in zip(start, end)))
        time.sleep(0.05)
    release(pane, end)
    time.sleep(0.3)


def click(pane, at, times=1, modifier=0):
    # As a finger does: presses a few milliseconds apart are a button that bounces.
    for _ in range(times):
        send(pane, report(modifier, at) + report(modifier, at, up=True))
        time.sleep(0.08)
    time.sleep(0.4)


def width(text):
    return sum(2 if unicodedata.east_asian_width(c) in "WF" else 0 if unicodedata.combining(c) else 1
               for c in text)


def find(pane, text, last=False):
    """The column and the row where `text` starts on the screen."""
    rows = list(enumerate(pane.screen().splitlines()))
    for y, row in reversed(rows) if last else rows:
        if text in row:
            return width(row[:row.index(text)]), y
    return None
