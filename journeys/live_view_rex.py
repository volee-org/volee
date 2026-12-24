"""Live view in Rex: the same journey as `live_view.py`, volee and the agents in Rex panes.

    python3 journeys/live_view_rex.py
"""
import journey as J
import live_view


def run(j):
    live_view.run(j, rex=True)


if __name__ == "__main__":
    J.main("live-view-rex", run, sandbox="gamma", description=__doc__, rex=True)
