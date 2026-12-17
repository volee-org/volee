"""The same, in a terminal that is in no multiplexer: see link_role.py.

    python3 journeys/link_role_nomux.py
"""
import journey as J
import link_role as L


def run(j):
    L.run(j, nomux=True)


if __name__ == "__main__":
    J.main("link-role-nomux", run, sandbox="beta", description=__doc__)
