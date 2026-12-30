"""A mission grows where the person set that volee looks after it (ADRs 0079 and 0084).

The same journey as `mission_grows.py`, with the practice `coordinator_worth` set apart to
`look_after` in `config.lua`. No advice is answered: the `volee launch` of the lead that adds
the second worker reads the fact and that position, and starts the fresh coordinator in the
same go. The agents are told once, the Journal says that volee did it by itself, and the way
back works. Then a start that fails for real, with a `claude` that cannot run: the mission is
given back at once, and nobody is awaited.

    VOLEE_JOURNEY_SANDBOXES=<folder> python3 journeys/mission_grows_itself.py
"""
import journey as J
import mission_grows


def run(j):
    mission_grows.run(j, itself=True)


if __name__ == "__main__":
    J.main("mission-grows-itself", run, sandbox="alpha", description=__doc__)
