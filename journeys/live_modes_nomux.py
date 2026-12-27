"""The same, with volee in no multiplexer and a background session: see live_modes.py.

    python3 journeys/live_modes_nomux.py
"""
import journey as J
import live_modes


def run(j):
    live_modes.run(j, nomux=True)


if __name__ == "__main__":
    J.main("live-modes-nomux", run, sandbox="beta", description=__doc__)
