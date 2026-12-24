"""volee in tuios: an agent opens inside volee, and goes in front in tuios.

A private tuios server of the run, a real haiku session in one of its tabs and volee in another.
Every key goes through the client of tuios. See muxkit.py for the steps, the same in tmux, tuios
and herdr.

    python3 journeys/multiplexer_tuios.py
"""
import journey as J
import muxkit


def run(j):
    muxkit.run(j, muxkit.Tuios)


if __name__ == "__main__":
    J.main("multiplexer-tuios", run, sandbox="beta", description=__doc__)
