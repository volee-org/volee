"""The same, in a terminal that is in no multiplexer: see question.py.

    python3 journeys/question_nomux.py
"""
import journey as J
import question as Q


def run(j):
    Q.run(j, nomux=True)


if __name__ == "__main__":
    J.main("question-nomux", run, sandbox="alpha", description=__doc__)
