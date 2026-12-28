"""The settings of an agent that runs are changed, and it goes on with its conversation, its role and
its messages: see tune.py, whose cases these are.

    python3 journeys/tune_change.py --volee <binary>
"""
import journey as J
import tune

PLAN = [(case, 1) for case in ("lead", "coordinator", "worker", "busy", "letter", "unknown")]


if __name__ == "__main__":
    J.main("tune-change", lambda j: tune.run(j, PLAN), description=__doc__)
