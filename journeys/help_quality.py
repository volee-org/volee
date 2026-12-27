"""Help and layout quality: what a new person reads, and the sizes it is read at.

Every `--help` of the command line, and the `?` help of every screen of the interface,
say something for each command, option and key; none of them (nor any screen) names the
branch's working name (`v2`), an old version, a person, or a personal path. The main screen
is whole at 80x24, 100x30 and 190x50: its frames are closed and its status line is there,
both on the demo and on the real, empty interface, and when the terminal is resized.

No agent, no sandbox, no model.

    python3 journeys/help_quality.py
"""
import re
import time

import journey as J

# What no help or screen may carry: a working name, an old version, a person, a personal path, a leftover.
FORBIDDEN = re.compile(
    r"\bv2\b|volee2|(?<![\d.])v?0\.(?:1[0-9]|[0-9])\.\d+(?![\d.])|(?<![\d.])0\.1[0-8](?![\d.])|\bjeff\b|lefloch|katsenkatorz|"
    r"/Users/|/home/[a-z]|rex-cockpit|tuios-cockpit|\bTODO\b|\bFIXME\b|lorem ipsum|\{\{|\}\}|unimplemented",
    re.IGNORECASE)
# The version of this checkout is allowed to be written, but not an earlier one.
VERSION = re.compile(r"(?<![\d.])\d+\.\d+\.\d+(?![\d.])")


def words_ok(text, version):
    """The forbidden things `text` carries, with the checkout's own version allowed."""
    found = [m.group(0) for m in FORBIDDEN.finditer(text)]
    found += [v for v in VERSION.findall(text) if v != version and v.startswith("0.")]
    return found


def workspace_version():
    manifest = J.read_text(J.REPOSITORY + "/Cargo.toml")
    return re.search(r'\[workspace\.package\][^\[]*?\nversion = "([^"]+)"', manifest).group(1)


def helps(j, path, found):
    done = j.volee(*path, "--help")
    found[" ".join(path) or "volee"] = done
    listed = re.search(r"^Commands:\n(.*?)(?=^\S|\Z)", done.stdout, re.MULTILINE | re.DOTALL)
    for name in re.findall(r"^  ([a-z][a-z-]*)", listed.group(1) if listed else "", re.MULTILINE):
        if name != "help":
            helps(j, path + [name], found)


def empty_descriptions(text):
    """The commands and options of a clap help that carry no description."""
    missing = []
    lines = text.splitlines()
    section = None
    for index, line in enumerate(lines):
        if re.match(r"^[A-Z][A-Za-z ]*:$", line):
            section = line
            continue
        if section in ("Commands:", "Options:", "Arguments:") and re.match(r"^ {2,6}[-<\w]", line):
            parts = re.split(r"\s{2,}", line.strip(), maxsplit=1)
            if len(parts) == 2 and parts[1].strip():
                continue
            nxt = lines[index + 1] if index + 1 < len(lines) else ""
            if nxt.startswith("          ") and nxt.strip() and not re.match(r"^ {2,6}[-<\w]", nxt):
                continue  # The description is on the next line.
            missing.append(line.strip())
    return missing


def key_rows_without_description(screen):
    """The rows of a keys window that name keys and say nothing about them."""
    missing = []
    for line in screen.splitlines():
        if "║" not in line:
            continue
        inner = line.split("║")[-2] if line.count("║") >= 2 else ""
        if not inner.startswith("    ") or not inner.strip():
            continue
        parts = re.split(r"\s{2,}", inner.strip())
        # `↑↓←→ hjkl   move`: the key may hold one space; a row of one short word is a key alone.
        if len(parts) == 1 and len(parts[0]) <= 18 and " " not in parts[0]:
            missing.append(inner.strip())
    return missing


def frame_whole(screen, rows, cols):
    """Whether what is drawn fits: the header, the status line, and every frame closed."""
    lines = screen.splitlines()
    shown = [line for line in lines if line.strip()]
    problems = []
    if not shown or "VOLEE" not in shown[0]:
        problems.append("no header")
    if len(shown) < 3 or not re.search(r"\bq\b", shown[-1]):
        problems.append("no status line: " + (shown[-1] if shown else ""))
    # Corners only: the tree draws its branches with `╰`.
    for left, bottom in (("╮", "╯"), ("┓", "┛"), ("╗", "╝")):
        if screen.count(left) != screen.count(bottom):
            problems.append("{} {} vs {} {}".format(screen.count(left), left, screen.count(bottom), bottom))
    if any(len(line) > cols for line in lines):
        problems.append("a line is wider than the terminal")
    return problems


def run(j):
    version = workspace_version()
    seen = []  # Every screen the journey looked at, for the final scan.

    # ---- the command line ---------------------------------------------------------------------------
    del j.env["VOLEE_COMMAND"]
    found = {}
    helps(j, [], found)
    j.check("every --help exits 0", len(found) > 25 and all(d.returncode == 0 for d in found.values()),
            [n for n, d in found.items() if d.returncode != 0])
    j.check("every command and option has a description",
            not {n: empty_descriptions(d.stdout) for n, d in found.items() if empty_descriptions(d.stdout)},
            {n: empty_descriptions(d.stdout) for n, d in found.items() if empty_descriptions(d.stdout)})
    j.check("every help starts with a line that says what the command does",
            all(d.stdout.strip().splitlines()[0].strip() and not d.stdout.startswith("Usage:")
                for d in found.values()),
            [n for n, d in found.items() if d.stdout.startswith("Usage:")])
    bad = {n: words_ok(d.stdout, version) for n, d in found.items() if words_ok(d.stdout, version)}
    j.check("no --help says v2, an old version, a person's name or a personal path", not bad, bad)
    j.check("--version names this checkout and a commit", j.volee("--version").stdout.startswith(
        "volee " + version + " ("))
    j.volee("config", "init")
    for name in ("config check", "repos ls", "theme ls", "daemon status", "doctor"):
        done = j.volee(*name.split())
        bad = words_ok(done.stdout + done.stderr, version)
        j.check("`volee {}` says nothing about v2, a person or an old version".format(name), not bad, bad)

    # ---- the demo: every view, its keys window ----------------------------------------------------------
    ui = j.interface("demo", cols=100, rows=30)
    j.require("the demo opens", ui.card("DEMO · invented agents", "y allow once"))
    views = [("1", "Tree", "TREE"), ("2", "All", "ALL"), ("3", "Messages", "Between agents"),
             ("4", "Journal", "JOURNAL"), ("5", "Worktrees", "WORKTREES")]
    for key, name, title in views:
        ui.keys(key)
        j.check("view {} ({}) is drawn".format(key, name), ui.sees(title), ui.screen()[-300:])
        seen.append(ui.screen())
        ui.keys("?")
        shown = ui.sees("keys", "EVERYWHERE", "esc close")
        text = ui.screen()
        seen.append(text)
        rows = key_rows_without_description(text)
        j.check("? on {} opens the keys, every key says what it does".format(name), shown and not rows,
                rows or text[-400:])
        ui.keys("Escape")
        j.check("esc closes the keys of {}".format(name), ui.lacks("EVERYWHERE"))
        if name == "Messages":  # A digit answers there: `esc` goes back to the Tree first.
            ui.keys("Escape")
            j.check("esc leaves Messages", ui.sees("[1 Tree]"), ui.screen()[:200])
    # The screens a key opens on an agent.
    for key, what, needle in (("o", "an open permission", "make migrate"),):
        ui.keys("1")
        ui.keys(key)
        ui.sees(needle)
        seen.append(ui.screen())
        ui.keys("?")
        text = ui.screen()
        seen.append(text)
        j.check("? on {} says something for every key".format(what),
                not key_rows_without_description(text), key_rows_without_description(text))
        ui.keys("Escape")
        ui.keys("Escape")
    ui.keys("Space", "a", "w")
    ui.sees("new", "WILL RUN")
    seen.append(ui.screen())
    j.check("the new-agent dialog names every field and key",
            ui.sees("what", "repository", "name", "agents", "model", "effort", "tab next field", "esc cancel"))
    ui.keys("Escape")
    ui.keys("Space", "u", "t")
    ui.sees("theme")
    seen.append(ui.screen())
    ui.keys("Escape")
    ui.keys("q")
    ui.sees("volee-ended 0")
    # The keys window is whole at the smallest size the main screen is promised at.
    small = j.interface("demo", cols=80, rows=24)
    small.card("y allow once")
    small.keys("?")
    text = small.screen()
    j.check("the keys window at 80x24 says that there is more, and how to close it",
            "more keys" in text and "esc close" in text, "\n".join(text.splitlines()[-8:]))
    seen.append(text)
    small.keys(*(["j"] * 30))
    text = small.screen()
    j.check("it scrolls to its last line", "No key decides in the first half second" in text,
            "\n".join(text.splitlines()[-8:]))
    seen.append(text)
    small.keys("Escape")

    # ---- the main screen at three sizes, and when it is resized ---------------------------------------------
    window = small.window
    for cols, rows in ((80, 24), (100, 30), (190, 50), (80, 24)):
        j.tmux("resize-window", "-t", window, "-x", str(cols), "-y", str(rows))
        time.sleep(1.5)
        screen = small.screen()
        seen.append(screen)
        problems = frame_whole(screen, rows, cols)
        j.check("demo, main screen at {}x{}: whole, frames closed, status line there".format(cols, rows),
                not problems and "refunds-api" in screen, problems or screen[-300:])
        j.check("demo at {}x{}: the card of the agent that waits shows its keys".format(cols, rows),
                "y allow" in screen, "")
    small.keys("q")
    small.sees("volee-ended 0")

    # ---- the real, empty interface ------------------------------------------------------------------------------
    j.require("the journey's daemon starts", j.start_daemon())
    ui = j.interface(cols=80, rows=24)
    j.require("the empty tree opens", ui.sees("no agent yet", timeout=30))
    for cols, rows in ((80, 24), (100, 30), (190, 50), (80, 24)):
        j.tmux("resize-window", "-t", ui.window, "-x", str(cols), "-y", str(rows))
        time.sleep(1.5)
        screen = ui.screen()
        seen.append(screen)
        # The empty tree draws the hierarchy as a drawing or, when it does not fit, as an outline.
        problems = [p for p in frame_whole(screen, rows, cols) if not p.startswith("no header")]
        j.check("empty tree at {}x{}: whole, frames closed, status line there".format(cols, rows),
                not problems and "VOLEE" in screen and "setup" in screen, problems)
    ui.keys("?")
    text = ui.screen()
    seen.append(text)
    j.check("? on the empty tree says something for every key",
            ui.sees("keys", "EVERYWHERE") and not key_rows_without_description(text),
            key_rows_without_description(text))
    ui.keys("Escape")
    ui.keys("Space", "u", "s")
    ui.sees("setup · repositories")
    seen.append(ui.screen())
    ui.keys("?")
    time.sleep(1)
    seen.append(ui.screen())
    ui.keys("Escape")
    ui.keys("Escape")
    ui.keys("q")
    ui.sees("volee-ended 0")

    # ---- the setup, on a first run -------------------------------------------------------------------------------
    import os
    os.remove(j.config_file)
    # A new person has not seen the guided start: Esc or Enter on an earlier screen writes the
    # `setup-seen` marker, and a removed config then no longer opens it (by design).
    try:
        os.remove(os.path.join(j.state_dir, "setup-seen"))
    except OSError:
        pass
    ui = j.interface(cols=100, rows=30)
    j.require("the setup opens", ui.sees("welcome to volee", timeout=30))
    for _ in range(2):
        seen.append(ui.screen())
        ui.keys("Enter")
        time.sleep(1)
    seen.append(ui.screen())
    ui.keys("Escape")
    ui.keys("Escape")
    ui.keys("q")
    ui.sees("volee-ended 0")
    j.config()

    # ---- the scan ------------------------------------------------------------------------------------------------------
    bad = {}
    for number, screen in enumerate(seen):
        found = words_ok(screen, version)
        if found:
            bad[number] = found
    j.check("none of the {} screens seen says v2, an old version, a person's name or a personal path".format(
        len(seen)), not bad, bad)


if __name__ == "__main__":
    J.main("help-quality", run, description=__doc__)
