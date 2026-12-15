"""The setup screens: the first run, `S`, the colours, the proposal, the repositories.

On a machine with no `config.lua` the setup opens by itself; Esc skips it and nothing is
written; `S` opens it again; the colours step previews a theme and Esc keeps the old one;
the proposal ticks only the repositories the person named; `o` shows the diff; Enter then
`y` writes `config.lua`, `tui.json` and the hooks of the ticked repositories only. With a
`config.lua` the setup does not come back by itself, and `S` lists the repositories, where
`+` and `x` write `repos.json`. A broken `repos.json` is reported and never rewritten.

The repositories are temporary ones the journey makes. No agent, no sandbox, no model.

    python3 journeys/setup_screens.py
"""
import json
import time
import os
import re

import journey as J

SGR = re.compile(r"\x1b\[[0-9;]*m")


def header_colours(ui):
    """The colour codes of the first line of the screen: they change with the theme."""
    first = ui.ansi().splitlines()[0] if ui.ansi() else ""
    return SGR.findall(first)


def line_of(ui, needle):
    """The line of the screen that holds `needle`, without the frame."""
    for line in ui.screen().splitlines():
        if needle in line:
            return line.strip(" ┃")
    return ""


def goto(ui, needle):
    """Moves the cursor (`▸`) down to the line that holds `needle`. Returns whether it got there."""
    for _ in range(25):
        if any("▸" in line and needle in line for line in ui.screen().splitlines()):
            return True
        ui.keys("Down", pause=0.2)
    return False


def make_repository(j, parent, name):
    path = os.path.join(parent, name)
    os.makedirs(path)
    J.write_text(os.path.join(path, "README.md"), "# " + name + "\n")
    for args in (["init", "-q", "-b", "main"], ["add", "-A"], ["commit", "-q", "-m", "init"]):
        done = j.run(["git", "-C", path, *args], env=j.env)
        if done.returncode != 0:
            raise RuntimeError("git: " + done.stderr)
    return path


def run(j):
    near = os.path.join(j.workdir, "code")
    far = os.path.join(j.workdir, "elsewhere")
    os.makedirs(near)
    os.makedirs(far)
    alpha = make_repository(j, near, "alpha1")
    beta = make_repository(j, near, "beta1")
    gamma = make_repository(j, near, "gamma1")
    delta = make_repository(j, far, "delta")
    repositories = [alpha, beta, gamma, delta]
    tui_json = os.path.join(j.config_dir, "tui.json")
    repos_json = os.path.join(j.config_dir, "repos.json")

    def hooks(path):
        return os.path.join(path, ".claude", "settings.local.json")

    def nothing_written(when):
        found = [path for path in [j.config_file, tui_json, repos_json] if os.path.exists(path)]
        found += [hooks(path) for path in repositories if os.path.exists(hooks(path))]
        return j.check("nothing is written " + when, not found, found or "")

    # An empty home has no config.lua, so its daemon would listen on volee's default port.
    # The daemon starts with one that sets a free port only, then it is removed: what the
    # interface sees is a first run.
    j.require("the journey's daemon starts, on a hook port of its own", j.start_daemon())
    os.remove(j.config_file)

    # ---- first run: it opens by itself, Esc skips ---------------------------------------------
    ui = j.interface(cwd=alpha, cols=200, rows=40)
    j.require("the setup opens by itself on a machine with no config.lua",
              ui.sees("welcome to volee", "what it found", "no config.lua: defaults", timeout=30))
    j.check("it is said that nothing has been written", ui.sees("setup · nothing has been written"))
    nothing_written("while the machine is shown")
    ui.keys("Escape")
    j.require("Esc skips the setup", ui.lacks("welcome to volee") and ui.sees("no agent yet"))
    nothing_written("after Esc")
    plain = header_colours(ui)
    j.check("the colours of the interface can be read", len(plain) > 3, plain[:3])

    # ---- S opens it again; the colours step previews, Esc keeps the old theme ------------------------
    ui.keys("S")
    j.require("S opens the setup again", ui.sees("welcome to volee"))
    # Enter is ignored while the machine is still being looked at.
    j.require("the machine is shown", ui.sees("beside alpha1"))
    ui.keys("Enter")
    j.require("Enter shows the colours", ui.sees("the colors of volee", "Follow the terminal"))
    ui.keys("Down", "Down")
    j.check("a theme is shown on the whole screen as the cursor reaches it",
            j.wait(lambda: header_colours(ui) != plain, 10), "")
    ui.keys("Escape")
    j.require("Esc skips the colours: the proposal comes, with no tui.json in it",
              ui.sees("what volee would write") and "tui.json" not in ui.screen(), ui.screen()[-500:])
    j.check("the old theme is back", j.wait(lambda: header_colours(ui) == plain, 10))
    nothing_written("on the proposal, after previewing a theme and Esc")
    ui.keys("Escape")
    j.require("Esc writes nothing and closes the setup", ui.lacks("what volee would write")
              and ui.sees("no agent yet"))
    nothing_written("after leaving the setup")

    # ---- the proposal -----------------------------------------------------------------------------------
    ui.keys("S")
    j.require("S opens it once more", ui.sees("welcome to volee"))
    j.check("it finds the repositories beside the one it runs in, and says why",
            ui.sees("alpha1", "beta1", "gamma1", "beside alpha1"))
    ui.keys("+")
    j.require("+ asks for a path", ui.sees("add a path", "tab complete"))
    ui.type(delta)
    ui.keys("Enter")
    j.require("a path outside is added", ui.sees("delta", "you typed its path"))
    ui.keys("+")
    ui.sees("add a path")
    ui.type(beta)
    ui.keys("Enter")
    j.check("a path of a neighbour is said to be typed", j.wait(
        lambda: "you typed its path" in line_of(ui, "beta1"), 10), line_of(ui, "beta1"))
    ui.keys("Enter")
    j.require("Enter shows the colours", ui.sees("the colors of volee"))
    ui.keys("Down", "Down")
    ui.keys("Enter")
    j.require("Enter keeps the theme and shows what volee would write",
              ui.sees("what volee would write", "the whole file") or ui.sees("what volee would write"))
    nothing_written("with the proposal on screen")

    def row(name):
        """The one line of a repository in the proposal: tick, name, path, what is done for it."""
        return line_of(ui, "] " + name + " ")

    def ticked(name):
        return "[x]" in row(name) or "[~]" in row(name)

    j.check("config.lua is proposed as a new file, ticked",
            "[x]" in line_of(ui, j.config_file) and "new file" in line_of(ui, j.config_file),
            line_of(ui, j.config_file))
    j.check("a repository the person typed outside is ticked", ticked("delta"), row("delta"))
    j.check("a repository the person typed, beside another, is ticked too",
            ticked("beta1"), row("beta1"))
    j.check("the repository volee runs in is ticked", ticked("alpha1"), row("alpha1"))
    j.check("a neighbour nobody named is not ticked",
            "[ ]" in row("gamma1") and "beside" in row("gamma1"), row("gamma1"))
    j.check("each repository is on one line, never listed twice",
            all(len([line for line in ui.screen().splitlines() if "] " + name + " " in line]) == 1
                for name in ("alpha1", "beta1", "gamma1", "delta")), ui.screen()[-900:])
    j.check("only the hooks of the repository volee runs in are ticked (no session runs elsewhere)",
            "+ hooks" in row("alpha1")
            and not any("+ hooks" in row(name) for name in ("beta1", "gamma1", "delta")),
            [row(name) for name in ("alpha1", "beta1", "gamma1", "delta")])
    j.check("the theme chosen is proposed as tui.json",
            "[x]" in line_of(ui, "tui.json") and "catppuccin-latte" in line_of(ui, "tui.json"),
            line_of(ui, "tui.json"))
    j.check("the automatic AI review is not ticked", "[ ]" in line_of(ui, "review every finished work"))

    ui.keys("o")
    j.check("o shows the file that would be written",
            ui.sees("the whole file", "repos = {", "delta", "return {"), ui.screen()[-500:])
    ui.keys("Escape")
    j.require("Esc closes the diff and stays in the setup", ui.lacks("the whole file")
              and ui.sees("what volee would write"))
    j.require("the line of delta can be reached", goto(ui, "] delta "), ui.screen()[-600:])
    ui.keys("o")
    j.check("o on a hooks line shows the hooks, with no token in clear",
            ui.sees("the whole file", "PermissionRequest", "Bearer <a token>"), ui.screen()[-400:])
    ui.keys("Escape")
    ui.keys("Space")
    j.check("space ticks the hooks of delta, on its one line",
            j.wait(lambda: "+ hooks" in line_of(ui, "] delta "), 10), line_of(ui, "] delta "))
    nothing_written("with the line ticked, before Enter")
    ui.keys("Enter")
    j.require("Enter asks before writing", ui.sees("Write 4 files?", "y yes"))
    nothing_written("while the question waits")
    ui.keys("n")
    j.check("another key than y takes the question away", ui.lacks("Write 4 files?"))
    nothing_written("after that key")
    ui.keys("Enter")
    ui.sees("Write 4 files?")
    ui.keys("y")
    j.require("y writes and says so", ui.sees("✓ wrote", "config.lua", "tui.json", timeout=30))
    j.check("the other repositories are said to be left as they were",
            ui.sees("left as they were") and "delta" in line_of(ui, "hooks in delta") + ui.screen())

    # ---- what was written ----------------------------------------------------------------------------------
    written = J.read_text(j.config_file) or ""
    j.check("config.lua lists the ticked repositories, alpha1, delta and beta1, and only them",
            delta in written and beta in written and alpha in written and gamma not in written,
            written[-300:])
    checked = j.volee("config", "check")
    j.check("`volee config check` accepts it", checked.returncode == 0 and "is valid" in checked.stdout,
            (checked.stdout + checked.stderr).strip()[:200])
    try:
        theme = json.loads(J.read_text(tui_json) or "{}")
    except json.JSONDecodeError:
        theme = {}
    j.check("tui.json holds the theme chosen", theme.get("theme") == "catppuccin-latte", theme)
    token = (J.read_text(os.path.join(j.state_dir, "hook-token")) or "").strip()
    try:
        entry = json.loads(J.read_text(hooks(delta)))["hooks"]["PermissionRequest"][0]["hooks"][0]
    except (TypeError, KeyError, IndexError, json.JSONDecodeError):
        entry = {}
    j.check("the hooks of delta post to a volee hook server, with this volee's token",
            str(entry.get("url", "")).endswith("/hooks/PermissionRequest") and token
            and entry.get("headers", {}).get("Authorization") == "Bearer " + token, entry.get("url"))
    others = [path for path in (beta, gamma) if os.path.exists(hooks(path))]
    j.check("no other repository got hooks", not others, others or "")
    # What was written has no hook port: from here on the journey's own config.lua is the
    # one that says it, so that nothing can start a daemon on volee's default port.
    j.config()

    ui.keys("Enter")
    j.check("Enter closes the setup on the tree", ui.lacks("what volee would write") and ui.sees("no agent yet"))
    ui.keys("q")
    j.require("q quits", ui.sees("volee-ended 0"))
    again = j.interface(cwd=j.workdir, cols=200, rows=40)
    j.require("volee opens again", again.sees("no agent yet", "daemon ok", timeout=30))
    j.check("with a config.lua the setup does not open by itself",
            "welcome to volee" not in (again.still(quiet=2) or again.screen()))

    # ---- the repositories screen: + adds, x forgets, in repos.json ----------------------------------------
    again.keys("S")
    j.require("S lists the repositories", again.sees("setup · repositories", "none yet"))
    again.keys("+")
    again.sees("add a path")
    again.type(gamma)
    again.keys("Enter")
    j.check("+ adds a repository, and says where", again.sees("Added gamma1", "repos.json"))
    try:
        listed = json.loads(J.read_text(repos_json) or "{}")
    except json.JSONDecodeError:
        listed = {}
    j.check("repos.json lists it", listed.get("repos", {}).get("gamma1", {}).get("path") == gamma, listed)
    j.check("`volee repos ls` agrees", gamma in j.volee("repos", "ls").stdout)
    time.sleep(2)  # keys are ignored while the machine is looked at again
    again.keys("x")
    j.require("x asks before forgetting", again.sees("Forget gamma1?", "The repository itself is not touched."))
    again.keys("y")
    j.check("y forgets it", again.sees("none yet"))
    try:
        left = json.loads(J.read_text(repos_json) or "{}")
    except json.JSONDecodeError:
        left = {"broken": True}
    j.check("repos.json no longer lists it, and the repository is untouched",
            "gamma1" not in left.get("repos", {}) and os.path.exists(os.path.join(gamma, "README.md")), left)

    # ---- a broken repos.json is reported, never rewritten -----------------------------------------------
    junk = "{ not json"
    J.write_text(repos_json, junk)
    listing = j.volee("repos", "ls")
    j.check("`repos ls` warns about the file and says where it is",
            "warning:" in listing.stdout and "repos.json" in listing.stdout, listing.stdout[:200])
    refused = j.volee("repos", "add", delta)
    j.check("`repos add` refuses and says why", refused.returncode != 0 and "repos.json" in refused.stderr,
            refused.stderr[:200])
    refused = j.volee("repos", "rm", "gamma1")
    j.check("`repos rm` does not rewrite it either", J.read_text(repos_json) == junk, refused.stderr[:100])
    again.keys("Escape")
    again.keys("S")
    again.sees("setup · repositories")
    again.keys("+")
    again.sees("add a path")
    again.type(delta)
    again.keys("Enter")
    j.check("the screen reports the broken file", again.sees("repos.json", "key must be a string"),
            line_of(again, "repos.json"))
    j.check("and repos.json is exactly what it was", J.read_text(repos_json) == junk,
            J.read_text(repos_json))


if __name__ == "__main__":
    J.main("setup-screens", run, description=__doc__)
