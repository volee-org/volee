"""A change of settings that is cut in the middle: the daemon is killed at three moments, or nobody
finds the agent after it. Never two sessions of one agent: see tune.py, whose cases these are.

    python3 journeys/tune_cut.py --volee <binary>
"""
import journey as J
import tune

PLAN = [("killed", 3), ("gone", 1)]


if __name__ == "__main__":
    J.main("tune-cut", lambda j: tune.run(j, PLAN), description=__doc__)
