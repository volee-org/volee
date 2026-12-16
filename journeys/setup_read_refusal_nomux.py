"""The setup session's read rules on the path with no multiplexer: see `setup_read_refusal`.

volee runs in a terminal that is in no multiplexer, the setup session goes to the background
and opens in volee, and the twin session has exactly the arguments volee gave it.

    python3 journeys/setup_read_refusal_nomux.py
"""
import journey as J
import setup_read_refusal as R


def run(j):
    R.run(j, nomux=True)


if __name__ == "__main__":
    J.main("setup-read-refusal-nomux", run, sandbox="volee-journeys", description=__doc__)
