"""volee in herdr: an agent opens inside volee, and goes in front in herdr.

A private herdr server of the run, a real haiku session in one of its tabs and volee in another.
Every key goes through the client of herdr. See muxkit.py for the steps, the same in tmux, tuios
and herdr.

    python3 journeys/multiplexer_herdr.py
"""
import journey as J
import muxkit


def run(j):
    muxkit.run(j, muxkit.Herdr)


if __name__ == "__main__":
    J.main("multiplexer-herdr", run, sandbox="gamma", description=__doc__)
