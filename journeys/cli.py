"""The command line: every help reads clean, and the commands that only look or set
up behave on an empty home.

No model is asked anything and no sandbox is used: the repository is a throwaway one.

    python3 journeys/cli.py
"""
import json
import os
import re
import subprocess

import journey as J

# What a help must never say: the branch's working name, or a version number.
STALE = re.compile(r"\bv2\b|volee2|(?<![\d.])\d+\.\d+\.\d+(?![\d.])|\bv?0\.\d+\b",
                   re.IGNORECASE)


def version():
    """The workspace version of this checkout."""
    manifest = J.read_text(os.path.join(J.REPOSITORY, "Cargo.toml"))
    return re.search(r'\[workspace\.package\][^\[]*?\nversion = "([^"]+)"', manifest).group(1)


def helps(j, path, found):
    """The `--help` of `path` and of every command under it."""
    done = j.volee(*path, "--help")
    found[" ".join(path)] = done
    listed = re.search(r"^Commands:\n(.*?)(?=^\S|\Z)", done.stdout, re.MULTILINE | re.DOTALL)
    for name in re.findall(r"^  ([a-z][a-z-]*)", listed.group(1) if listed else "", re.MULTILINE):
        if name != "help":
            helps(j, path + [name], found)


def run(j):
    # This journey types nothing into a pane: the help reads as a person reads it,
    # with the plain name rather than the wrapper's path.
    del j.env["VOLEE_COMMAND"]
    repository = j.scratch_repository("app")

    def expect(what, args, code=0, has=(), lacks=()):
        """Runs `volee <args>` and checks its exit status and what it says."""
        done = j.volee(*args)
        said = done.stdout + done.stderr
        j.check("volee {}: {}".format(" ".join(args).replace(j.workdir, "…"), what),
                done.returncode == code and all(text in said for text in has)
                and not any(text in said for text in lacks),
                "" if done.returncode == code and all(text in said for text in has)
                else "exit {} · {!r}".format(done.returncode, said.strip()[:300]))
        return done

    def parsed(done):
        try:
            return json.loads(done.stdout)
        except json.JSONDecodeError:
            return None

    # ---- what the binary says of itself ----------------------------------------
    found = {}
    helps(j, [], found)
    broken = [name for name, done in found.items()
              if done.returncode != 0 or "Usage: volee" not in done.stdout
              or done.stdout.startswith("Usage:")]
    j.check("every --help exits 0, says what the command does and how to type it",
            len(found) > 25 and not broken, broken or "{} commands".format(len(found)))
    stale = {name: STALE.findall(done.stdout) for name, done in found.items()
             if STALE.search(done.stdout)}
    j.check("no --help speaks of v2, volee2 or a version", not stale, stale or "")
    expect("is this checkout's version", ["--version"], has=["volee " + version() + " ("])
    for shell in ("bash", "elvish", "fish", "powershell", "zsh"):
        expect("writes a completion script", ["completions", shell], has=["volee"])

    # ---- config and repositories, which need no daemon -------------------------
    os.remove(j.config_file)
    expect("names the journey's file", ["config", "path"], has=[j.config_file])
    expect("says the defaults are used", ["config", "check"], has=["using the defaults"])
    expect("writes an example", ["config", "init"], has=["Wrote " + j.config_file])
    expect("accepts the example", ["config", "check"], has=["is valid"])
    example = J.digest(j.config_file)
    j.volee("config", "init")
    j.check("`config init` leaves a file that is there as it is", J.digest(j.config_file) == example)
    expect("says none is listed", ["repos", "ls"], has=["No repository listed"])
    expect("adds one", ["repos", "add", repository], has=["Added app"])
    expect("lists it", ["repos", "ls"], has=["app", repository, "repos.json"])
    expect("does not add it twice", ["repos", "add", repository], has=["already listed"])
    expect("forgets it", ["repos", "rm", "app"], has=["Removed app"])
    expect("refuses an unknown name", ["repos", "rm", "nothing"], code=1,
           has=["no repository is listed"])
    j.check("the repository itself is untouched",
            os.path.exists(os.path.join(repository, "README.md")))

    # ---- themes ----------------------------------------------------------------
    j.config()  # From here on a command may start a daemon: on the journey's port.
    expect("marks the one in use", ["theme", "ls"], has=["* auto", "nord"])
    expect("no command so far started one", ["daemon", "status"], has=["not running"])
    # The daemon changes the settings (ADR 0066): the command starts it when none runs.
    expect("chooses one", ["theme", "set", "nord"])
    expect("the choice started it, with the journey's files", ["daemon", "status"],
           has=["volee daemon " + version(), j.socket, j.state_dir])
    j.daemon_status()
    expect("marks the chosen one", ["theme", "ls"], has=["* nord"], lacks=["* auto"])
    expect("refuses an unknown one", ["theme", "set", "nope"], code=1, has=['no theme "nope"'])
    expect("a refused one changes nothing", ["theme", "ls"], has=["* nord"], lacks=["* auto"])

    # ---- the daemon --------------------------------------------------------------
    expect("stops the one the theme started", ["daemon", "stop"], has=["Stopped"])
    expect("says it is not running", ["daemon", "status"], has=["not running"])
    expect("keeps the chosen one without a daemon", ["theme", "ls"], has=["* nord"], lacks=["* auto"])
    expect("starts", ["daemon", "start"], has=["Started"])
    expect("says it runs, with the journey's files", ["daemon", "status"],
           has=["volee daemon " + version(), j.socket, j.state_dir])
    j.daemon_status()
    expect("lists no agent", ["ls"], has=["No agents"])
    j.check("volee ls --json is an empty list", parsed(j.volee("ls", "--json")) == [])
    expect("finds nothing wrong", ["anomalies"], has=["Nothing wrong found"])
    j.check("volee anomalies --json is an empty list", parsed(j.volee("anomalies", "--json")) == [])
    expect("lists no session", ["agents"], has=["No agents are running"])
    listed = parsed(j.volee("agents", "--json", "--all")) or {}
    j.check("volee agents --json is read without error",
            listed.get("agents") == [] and listed.get("error") is None, listed)
    expect("has no event", ["events"], has=["No events match"])
    j.check("volee events --json is an empty list", parsed(j.volee("events", "--json")) == [])
    expect("has no mission", ["mission", "ls"], has=["No open missions"])
    j.check("volee mission ls --all --json is an empty list",
            parsed(j.volee("mission", "ls", "--all", "--json")) == [])

    # ---- what was found, and the hooks -------------------------------------------
    detected = parsed(j.volee("setup", "--detect", "--json")) or {}
    j.check("volee setup --detect --json reads the machine",
            (detected.get("claude") or {}).get("supported")
            and (detected.get("configuration") or {}).get("hook_port") == j.port,
            (detected.get("claude") or {}).get("version"))
    expect("prints what it would install", ["daemon", "install", "--print"], has=[j.binary[-12:]])
    j.check("and installs nothing",
            not os.path.exists(os.path.join(j.home, "Library", "LaunchAgents"))
            and not os.path.exists(os.path.join(j.home, ".config", "systemd")))
    hooks = os.path.join(repository, ".claude", "settings.local.json")
    expect("finds the daemon and says the hooks are missing", ["doctor", "--project", repository],
           has=["agents setup", "hook server answers on 127.0.0.1:{}".format(j.port)])
    j.check("and a diagnosis writes nothing", not os.path.exists(hooks))
    expect("writes the hooks when asked",
           ["agents", "setup", "--agent", "claude", "--project", repository],
           has=["write 18 hook entries in " + hooks])
    written = J.read_text(hooks) or ""
    j.check("the hooks are commands that find this daemon by its home, with no port and no token",
            "VOLEE_HOOK=1 VOLEE_STATE_DIR=" + j.state_dir in written
            and " hook PermissionRequest" in written and "127.0.0.1" not in written
            and "Bearer" not in written)
    expect("takes them out again", ["doctor", "--remove", "--project", repository],
           has=["remove 18 hook entries"])
    j.check("and the file volee had made is gone", not os.path.exists(hooks))
    expect("refuses a project outside a repository", ["doctor", "--project", j.home], code=1,
           has=["not in a git repository"])

    # The harness itself: a session never reads the person's own settings.
    try:
        J.check_sources("user,project")
        refused = False
    except ValueError as error:
        refused = "never read" in str(error)
    j.check("Journey.agent refuses the `user` setting source", refused)
    J.check_sources("project,local")
    shim = os.path.join(j.workdir, "bin", "claude")
    plain = {k: v for k, v in j.env.items() if k != "CLAUDE_CONFIG_DIR"}
    for name, env in (("no CLAUDE_CONFIG_DIR", plain),
                      ("the person's own ~/.claude", dict(plain, CLAUDE_CONFIG_DIR=J.CLAUDE_DIR)),
                      ("a folder outside the run", dict(plain, CLAUDE_CONFIG_DIR="/tmp"))):
        done = subprocess.run([shim, "--version"], capture_output=True, text=True, env=env)
        j.check("the claude shim refuses " + name,
                done.returncode == 97 and "refused" in done.stderr, done.stderr.strip()[:120])
    done = subprocess.run([shim, "--version"], capture_output=True, text=True, env=j.env)
    j.check("and passes a harmless call, with the run's own configuration",
            done.returncode == 0 and done.stdout.strip(), done.stdout[:40])

    expect("stops", ["daemon", "stop"], has=["Stopped"])
    expect("says it is not running", ["daemon", "status"], has=["not running"])
    expect("stopping twice is no error", ["daemon", "stop"], has=["not running"])


if __name__ == "__main__":
    J.main("cli", run, description=__doc__)
