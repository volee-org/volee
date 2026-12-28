"""The settings of an agent changed in the window, and what a change never touches: the mode the
person took, the rights, a session of the person. See tune.py, whose cases these are.

    python3 journeys/tune_window.py --volee <binary>
"""
import journey as J
import tune

PLAN = [(case, 1) for case in ("window", "mode", "rights", "stranger")]


if __name__ == "__main__":
    J.main("tune-window", lambda j: tune.run(j, PLAN), description=__doc__)
