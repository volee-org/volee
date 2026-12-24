"""volee in tmux: an agent opens inside volee, and goes in front in tmux.

A private tmux server of the run, a real haiku session in one of its tabs and volee in another.
Every key goes through the client of tmux. See muxkit.py for the steps, the same in tmux, tuios
and herdr.

    python3 journeys/multiplexer_tmux.py
"""
import journey as J
import muxkit


def run(j):
    muxkit.run(j, muxkit.Tmux)


if __name__ == "__main__":
    J.main("multiplexer-tmux", run, sandbox="alpha", description=__doc__)
