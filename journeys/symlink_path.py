"""A path typed through a symbolic link: the `+` dialog completes and accepts it.

The sandbox is reached by a link in a temporary folder; the path stays as typed.

    python3 journeys/symlink_path.py
"""
import os
import tempfile

import common as C
import journey as J
from common import to_field


def run(j):
    link_dir = os.path.realpath(tempfile.mkdtemp(prefix="vj-links-", dir="/tmp"))
    link = os.path.join(link_dir, "alpha-link")
    os.symlink(j.sandbox.path, link)
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface()
    j.require("the Tree is up", C.up(ui))
    ui.keys("Space", "a", "w")
    j.require("the dialog opens on what is wanted", ui.sees("new mission", "▸ what"))
    ui.type("Say what this repository is")
    j.require("the cursor goes to the path", to_field(ui, "path"))
    ui.type(link_dir + "/alpha-l")
    j.check("a suggestion lists the link, said to be a repository",
            ui.sees("› " + link + "/", "git repository"))
    ui.keys("Tab")
    j.check("tab completes the link, as typed", ui.sees("path         " + link + "/"))
    ui.show("the dialog on a link")
    ui.keys("Tab")
    j.check("the link is accepted: the dialog moves on to the name",
            ui.sees("▸ name") and not ui.sees("not a directory", timeout=1))
    j.check("the path is still the link, never the folder behind it",
            ui.sees("path         " + link + "/", timeout=2))
    ui.keys("Escape")
    os.unlink(link)
    os.rmdir(link_dir)


if __name__ == "__main__":
    J.main("symlink-path", run, sandbox="alpha", description=__doc__)
