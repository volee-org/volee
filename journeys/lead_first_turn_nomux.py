"""The same, in a terminal that is in no multiplexer: see lead_first_turn.py.

    python3 journeys/lead_first_turn_nomux.py
"""
import journey as J
import lead_first_turn as L


def run(j):
    L.run(j, nomux=True)


if __name__ == "__main__":
    J.main("lead-first-turn-nomux", run, sandbox="beta", description=__doc__)
