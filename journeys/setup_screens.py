"""The setup screens: the first run, `S`, the colours, the choices, the AIs, the projects.

On a machine with no `config.lua` the setup opens by itself; Esc skips it and nothing is
written; `S` opens it again; the colours step previews a theme and Esc keeps the old one;
the choices connect volee to Claude Code and say what `config.lua` would hold; Enter then `y`
writes `config.lua`, `tui.json` and the connection, and nothing about the projects. The AI
step names Codex and refuses it; `m` lists the projects by hand, and only the ticked ones go
in `repos.json`. With a `config.lua` the setup does not come back by itself, and `S` lists the
projects, where `space` lists a seen one and `x` forgets one. A broken `repos.json` is reported
and never rewritten.

The projects are temporary ones the journey makes under its own home, and the detection reads
only that home: the folders of its `.claude/projects` stand for a history. The account settings
volee writes are those of the journey's home, never the person's. No agent, no sandbox, no model.

    python3 journeys/setup_screens.py
"""
import json
import os
import re
import time

import common as C
import journey as J
import nomux as N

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


def make_repository(j, parent, name, marks=()):
    path = os.path.join(parent, name)
    os.makedirs(path)
    J.write_text(os.path.join(path, "README.md"), "# " + name + "\n")
    for mark in marks:
        if mark.endswith("/"):
            os.makedirs(os.path.join(path, mark))
            J.write_text(os.path.join(path, mark, "x"), "")
        else:
            J.write_text(os.path.join(path, mark), "")
    for args in (["init", "-q", "-b", "main"], ["add", "-A"], ["commit", "-q", "-m", "init"]):
        done = j.run(["git", "-C", path, *args], env=j.env)
        if done.returncode != 0:
            raise RuntimeError("git: " + done.stderr)
    return path


def run(j):
    # The account settings volee writes are those of this run's home.
    account = os.path.join(j.home, ".claude", "settings.json")
    j.env["CLAUDE_CONFIG_DIR"] = os.path.join(j.home, ".claude")
    j._write_wrapper()
    real = J.digest(J.ACCOUNT_SETTINGS)

    near = os.path.join(j.home, "code")
    far = os.path.join(j.home, "elsewhere")
    os.makedirs(near)
    os.makedirs(far)
    alpha = make_repository(j, near, "alpha1")                      # volee runs in it: no mark
    beta = make_repository(j, near, "beta1", ["CLAUDE.md"])         # a mark of Claude Code
    gamma = make_repository(j, near, "gamma1", ["AGENTS.md"])       # a mark of no AI in particular
    delta = make_repository(j, far, "delta", [".codex/"])           # a mark of Codex
    zeta = make_repository(j, far, "zeta")                          # known by history only
    repositories = [alpha, beta, gamma, delta, zeta]
    # A history of Claude Code: the name of a folder, as Claude Code writes it.
    named = re.sub(r"[^A-Za-z0-9]", "-", zeta)
    os.makedirs(os.path.join(j.home, ".claude", "projects", named))
    tui_json = os.path.join(j.config_dir, "tui.json")
    repos_json = os.path.join(j.config_dir, "repos.json")

    def nothing_written(when):
        found = [path for path in [j.config_file, tui_json, repos_json, account]
                 if os.path.exists(path)]
        found += [path for path in repositories
                  if os.path.exists(os.path.join(path, ".claude", "settings.local.json"))]
        return j.check("nothing is written " + when, not found, found or "")

    # An empty home has no config.lua, so its daemon would listen on volee's default port.
    # The daemon starts with one that sets a free port only, then it is removed: what the
    # interface sees is a first run.
    j.require("the journey's daemon starts, on a hook port of its own", j.start_daemon())
    os.remove(j.config_file)

    # ---- first run: it opens by itself, Esc skips ---------------------------------------------
    ui = j.interface(cwd=alpha, cols=200, rows=40)
    j.require("the setup opens by itself on a machine with no config.lua",
              ui.sees("welcome to volee", "what it found", "projects", timeout=30))
    j.check("the AIs seen are named, Codex as not supported yet",
            ui.sees("Claude Code", "Codex", "not supported yet"), ui.screen()[-900:])
    j.check("the screen offers no path to type", "add a path" not in ui.screen())
    j.check("it is said that nothing has been written", ui.sees("setup · nothing has been written"))
    nothing_written("while the machine is shown")
    ui.keys("Escape")
    j.require("Esc skips the setup", ui.lacks("welcome to volee") and ui.sees("no agent yet"))
    nothing_written("after Esc")
    plain = header_colours(ui)
    j.check("the colours of the interface can be read", len(plain) > 3, plain[:3])

    # ---- S opens it again; the colours step previews, Esc keeps the old theme ------------------------
    ui.keys("Space", "u", "s")
    j.require("S opens the setup again", ui.sees("welcome to volee", "4 where an AI left its marks"))
    ui.keys("Enter")
    C.past_language(ui)
    j.require("Enter shows the colours", ui.sees("the colors of volee", "Follow the terminal"))
    ui.keys("Down", "Down")
    j.check("a theme is shown on the whole screen as the cursor reaches it",
            j.wait(lambda: header_colours(ui) != plain, 10), "")
    ui.keys("Escape")
    # Nobody answered what volee does of good practice by itself: it is asked once, here.
    j.require("Esc skips the colours: good practice is asked, the cursor on `volee proposes`",
              C.keeps_practice(ui), ui.screen()[-900:])
    j.require("then the choices come, with no tui.json in them",
              ui.sees("your choices") and "tui.json" not in ui.screen(), ui.screen()[-500:])
    j.check("the old theme is back", j.wait(lambda: header_colours(ui) == plain, 10))
    j.check("volee is offered the connection, ticked", "[x]" in line_of(ui, "connect volee to"),
            line_of(ui, "connect volee to"))
    j.check("the automatic AI review is not ticked", "[ ]" in line_of(ui, "review every finished work"))
    nothing_written("on the choices, after previewing a theme and Esc")
    ui.keys("Escape")
    j.require("Esc writes nothing and closes the setup", ui.lacks("your choices")
              and ui.sees("no agent yet"))
    nothing_written("after leaving the setup")

    # ---- the choices ---------------------------------------------------------------------------------
    ui.keys("Space", "u", "s")
    j.require("S opens it once more", ui.sees("welcome to volee", "4 where an AI left its marks"))
    ui.keys("Enter")
    C.past_language(ui)
    j.require("Enter shows the colours", ui.sees("the colors of volee"))
    ui.keys("Down", "Down", "Enter")
    j.require("Enter keeps the theme; good practice is asked again, since nothing was written",
              C.keeps_practice(ui), ui.screen()[-900:])
    j.require("Enter keeps it and shows the choices", ui.sees("your choices", "catppuccin-latte"))
    j.check("the theme chosen is a line of the choices",
            "[x]" in line_of(ui, "catppuccin-latte"), line_of(ui, "catppuccin-latte"))
    j.check("config.lua is said to be new, for the person to fill",
            ui.sees(j.config_file.replace(j.home, "~"), "new file, for you to fill"))
    ui.keys("o")
    j.check("o shows the file that would be written: no repository in it",
            ui.sees("the whole file", "return {") and "review.auto" not in ui.screen()
            and "repos = {" not in ui.screen() and "path =" not in ui.screen(), ui.screen()[-600:])
    j.check("o names, in full on its own line, the account file the connection touches",
            any(re.fullmatch(r"[┃│║ ]*([/~]\S*settings\.json)[┃│║ ]*", line)
                for line in ui.screen().splitlines()), ui.screen()[-700:])
    ui.keys("Escape")
    nothing_written("with the choices on screen")
    ui.keys("Enter")
    j.require("Enter asks before writing", ui.sees("Write ", " changes?", "y yes"))
    nothing_written("while the question waits")
    ui.keys("n")
    j.check("another key than y takes the question away", ui.lacks(" changes?"))
    nothing_written("after that key")
    ui.keys("Enter")
    ui.sees("Write ", " changes?")
    ui.keys("y")
    j.require("y writes and goes on to the AIs",
              ui.sees("choose your AI", "config.lua written", "volee is connected", timeout=30))

    # ---- what was written ----------------------------------------------------------------------------------
    written = J.read_text(j.config_file) or ""
    j.check("config.lua holds no project", "repos = {" not in written
            and not any(path in written for path in repositories), written[-300:])
    checked = j.volee("config", "check")
    j.check("`volee config check` accepts it", checked.returncode == 0 and "is valid" in checked.stdout,
            (checked.stdout + checked.stderr).strip()[:200])
    j.check("config.lua holds no choice either: it would win over the next one",
            "review =" not in written, written[-300:])
    settings = json.loads(J.read_text(os.path.join(j.config_dir, "settings.json")) or "{}")
    j.check("the automatic review is off, with nothing written: nobody chose it",
            "review" not in settings and any(
                line.split()[:3] == ["review.auto", "off", "default"]
                for line in j.volee("config", "ls").stdout.splitlines()), settings)
    try:
        theme = json.loads(J.read_text(tui_json) or "{}")
    except json.JSONDecodeError:
        theme = {}
    j.check("tui.json holds the theme chosen", theme.get("theme") == "catppuccin-latte", theme)
    try:
        hooks = json.loads(J.read_text(account) or "{}").get("hooks", {})
    except json.JSONDecodeError:
        hooks = {}
    j.check("the connection is in the settings of this run's account, as hooks",
            "PermissionRequest" in hooks, list(hooks))
    j.check("no repository got a settings file of its own", not any(
        os.path.exists(os.path.join(path, ".claude", "settings.local.json"))
        for path in repositories))
    j.check("the person's own account settings did not change", J.account_left_alone(real))
    j.config()  # the journey's own config.lua says the hook port again

    # ---- the AIs --------------------------------------------------------------------------------------------
    j.check("the AIs are listed, Claude Code first",
            ui.sees("THE AIS OF THIS MACHINE", "Claude Code", "volee works with it"), ui.screen()[-600:])
    ui.keys("Down")
    j.check("the cursor goes to Codex", j.wait(
        lambda: any("▸" in line and "Codex" in line for line in ui.screen().splitlines()), 5), ui.screen())
    ui.keys("Enter")
    j.check("Codex is named and refused, nothing opens", ui.sees("Codex: not supported yet."), ui.screen())

    # ---- by hand: the projects -----------------------------------------------------------------------------
    ui.keys("m")
    j.require("m lists the projects volee saw", ui.sees("your projects", "alpha1", "beta1", "delta"))

    def row(name):
        return line_of(ui, "] " + name + " ")

    j.check("the directory volee runs in is ticked", "[x]" in row("alpha1"), row("alpha1"))
    j.check("a mark of Claude Code ticks the project", "[x]" in row("beta1"), row("beta1"))
    j.check("what Claude Code's history names is ticked, with no mark", "[x]" in row("zeta"), row("zeta"))
    j.check("the mark of another AI is seen, not ticked", "[ ]" in row("delta"), row("delta"))
    j.check("a file no AI claims (AGENTS.md) is not proposed", "gamma1" not in ui.screen())
    ui.keys("Down", "Down", "Down")  # to delta (alpha1, beta1, delta, zeta by path order)
    for _ in range(4):
        if "▸" in row("delta"):
            break
        ui.keys("Up")
    ui.keys("Space")
    j.check("space ticks it", j.wait(lambda: "[x]" in row("delta"), 10), row("delta"))
    j.check("no repos.json yet", not os.path.exists(repos_json))
    ui.keys("Enter")
    j.require("one Enter lists them and shows the result", N.to_end(j, ui))
    try:
        listed = json.loads(J.read_text(repos_json) or "{}").get("repos", {})
    except json.JSONDecodeError:
        listed = {}
    j.check("repos.json lists exactly the ticked projects",
            sorted(v.get("path") for v in listed.values()) == sorted([alpha, beta, delta, zeta]),
            listed)
    j.check("config.lua is still without a project", "path =" not in (J.read_text(j.config_file) or ""))
    j.check("the person's own account settings still did not change", J.account_left_alone(real))

    time.sleep(1)  # The screen came by itself: a key of the first half second is not taken.
    ui.keys("Enter")
    j.check("Enter closes the setup on the tree", ui.lacks("you're set") and ui.sees("no agent yet"))
    j.require("q quits", C.quits(ui))
    again = j.interface(cwd=j.workdir, cols=200, rows=40)
    j.require("volee opens again", C.joined(again) and again.sees("no agent yet"))
    j.check("with a config.lua the setup does not open by itself",
            "welcome to volee" not in (again.still(quiet=2) or again.screen()))

    # ---- the projects screen: space lists a seen one, x forgets, in repos.json -------------------------------
    again.keys("Space", "u", "s")
    j.require("S lists the projects", again.sees("setup · projects", "alpha1", "added here"))
    j.check("no way to type a path is offered", "add a path" not in again.screen())
    time.sleep(2)  # keys are ignored while the machine is looked at again
    again.keys("x")
    j.require("x asks before forgetting", again.sees("Forget alpha1?", "The repository itself is not touched."))
    again.keys("y")
    j.check("y forgets it", j.wait(lambda: "alpha1" not in (J.read_text(repos_json) or ""), 15))
    j.check("the repository is untouched", os.path.exists(os.path.join(alpha, "README.md")))
    time.sleep(2)

    # ---- a broken repos.json is reported, never rewritten -----------------------------------------------
    junk = "{ not json"
    J.write_text(repos_json, junk)
    listing = j.volee("repos", "ls")
    j.check("`repos ls` warns about the file and says where it is",
            "warning:" in listing.stdout and "repos.json" in listing.stdout, listing.stdout[:200])
    refused = j.volee("repos", "add", delta)
    j.check("`repos add` refuses and says why", refused.returncode != 0 and "repos.json" in refused.stderr,
            refused.stderr[:200])
    again.keys("Escape")
    again.keys("Space", "u", "s")
    j.check("the screen reports the broken file", again.sees("setup · projects", "repos.json"),
            line_of(again, "repos.json"))
    j.check("and repos.json is exactly what it was", J.read_text(repos_json) == junk,
            J.read_text(repos_json))
    j.check("the person's own account settings never changed", J.account_left_alone(real))


if __name__ == "__main__":
    # volee finds a folder of the history again by listing each one above it.
    J.main("setup-screens", run, lists_tmp=True, description=__doc__)
