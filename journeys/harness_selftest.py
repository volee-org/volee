"""The harness checks itself, with no claude, no token and no volee: its shim, its token rule, its
masking and its scans, against a stub that stands for claude and a token that is made up.

    python3 journeys/harness_selftest.py

Exit status 0 only when every check passed. Not a journey: it needs nothing of the machine but
python3, `ps` and `lsof`.
"""
import io
import json
import os
import stat
import subprocess
import sys
import tempfile

import journey as J
import nomux as N

FAKE = "fake-selftest-token-0123456789abcdef"
results = []


def check(what, passed, seen=""):
    results.append(bool(passed))
    print(("PASS " if passed else "FAIL ") + what + (": " + str(seen) if seen else ""), flush=True)


def private_token(root, text):
    folder = os.path.join(root, "tokens")
    os.makedirs(folder, mode=0o700, exist_ok=True)
    os.chmod(folder, 0o700)
    path = os.path.join(folder, "claude-oauth-token")
    with open(path, "w") as file:
        file.write(text)
    os.chmod(path, 0o600)
    return path


def main():
    root = os.path.realpath(tempfile.mkdtemp(prefix="vj-selftest-"))
    run = os.path.join(root, "run")
    config = os.path.join(run, "home", ".claude")
    os.makedirs(config)
    # A stand-in for claude: says what it got, never the token itself.
    stub = os.path.join(root, "stub")
    sessions = json.dumps([{"sessionId": "a", "cwd": run, "name": "vj-x-1"},
                           {"sessionId": "b", "cwd": root, "name": "vj-x-2"},
                           {"sessionId": "c", "cwd": run, "name": "other"}])
    J.write_text(stub, '#!/bin/sh\nif [ "$1" = agents ]; then echo \'' + sessions + '\'; exit 0; fi\nif [ -n "$CLAUDE_CODE_OAUTH_TOKEN" ]; then echo "token:yes:${#CLAUDE_CODE_OAUTH_TOKEN}"; '
                 'else echo token:no; fi\necho "config:$CLAUDE_CONFIG_DIR"\necho "home:$HOME"\n'
                 'echo "args:$*"\nif [ "$1" = agents ]; then echo \'[]\'; fi\n')
    os.chmod(stub, 0o755)
    allowed = os.path.join(run, "allowed.json")
    J.write_text(allowed, json.dumps({"roots": [run], "prefix": "vj-x", "ids": []}))
    token_file = private_token(root, FAKE + "\n")
    shim = os.path.join(run, "bin", "claude")
    os.makedirs(os.path.dirname(shim))
    J.render_shim(shim, stub, allowed, run, token_file=token_file, real_dir=os.path.join(root, "person", ".claude"),
                  home="/the/persons/home")
    person = os.path.join(root, "person", ".claude")
    os.makedirs(person)
    base = {k: v for k, v in os.environ.items() if k not in ("CLAUDE_CONFIG_DIR", "CLAUDE_CODE_OAUTH_TOKEN")}

    def call(env_extra, *args, drop=()):
        env = {k: v for k, v in base.items() if k not in drop}
        env.update(env_extra)
        done = subprocess.run([shim, *args], capture_output=True, text=True, env=env)
        return done.returncode, done.stdout, done.stderr

    # ---- what the shim refuses
    code, out, err = call({})
    check("no CLAUDE_CONFIG_DIR: refused, exit 97, with a clear message",
          code == 97 and "refused" in err and "CLAUDE_CONFIG_DIR" in err, err.strip())
    code, out, err = call({"CLAUDE_CONFIG_DIR": person}, "--bg", "x")
    check("the person's own ~/.claude (here a stand-in): refused, and nothing ran", code == 97 and out == "", err.strip())
    link = os.path.join(run, "link")
    os.symlink(person, link)
    code, out, err = call({"CLAUDE_CONFIG_DIR": link}, "--bg", "x")
    check("a link to the person's ~/.claude is refused too (real path)", code == 97 and out == "", err.strip())
    code, out, err = call({"CLAUDE_CONFIG_DIR": root}, "--bg", "x")
    check("a folder outside the run is refused", code == 97 and out == "", err.strip())

    # ---- what it hands over
    code, out, err = call({"CLAUDE_CONFIG_DIR": config}, "--bg", "x")
    check("the run's own directory is accepted", code == 0 and "config:" + config in out, out)
    check("the token reaches claude, in its environment only (its length shows, never its value)",
          "token:yes:%d" % len(FAKE) in out, out)
    check("the token is not in the shim's output or messages", FAKE not in out + err)
    check("claude gets the person's HOME (for `~`) with the run's configuration directory",
          "home:/the/persons/home" in out and "config:" + config in out, out)
    code, out, err = call({"CLAUDE_CONFIG_DIR": config}, "--setting-sources", "user,project")
    check("the `user` source is allowed once the configuration is the run's (it is the run's account file)",
          code == 0 and "args:--setting-sources user,project" in out, out + err)
    code, out, err = call({"CLAUDE_CONFIG_DIR": config}, "agents", "--json")
    kept = [x["sessionId"] for x in json.loads(out)] if code == 0 else None
    check("`agents --json` is still filtered to the run: its prefix and folders only", kept == ["a"], out[:120])

    # ---- no token: no run
    os.remove(token_file)
    code, out, err = call({"CLAUDE_CONFIG_DIR": config}, "--bg", "x")
    check("no token file: the shim refuses, no fallback", code == 97 and "token" in err and out == "", err.strip())
    for text, what in (("", "empty"), ("  \n", "blank")):
        path = private_token(root, text)
        try:
            J.load_token(path)
            check("load_token refuses an " + what + " file", False)
        except SystemExit as stopped:
            check("load_token refuses an " + what + " file, without saying anything secret",
                  "empty" in str(stopped) and FAKE not in str(stopped), stopped)
    try:
        J.load_token(os.path.join(root, "nowhere", "claude-oauth-token"))
        check("load_token refuses a missing file", False)
    except SystemExit as stopped:
        check("load_token refuses a missing file and says how to make one", "setup-token" in str(stopped), stopped)
    path = private_token(root, FAKE)
    os.chmod(path, 0o644)
    try:
        J.load_token(path)
        check("load_token refuses a file others can read", False)
    except SystemExit:
        check("load_token refuses a file others can read", True)
    os.chmod(path, 0o600)
    os.chmod(os.path.dirname(path), 0o755)
    try:
        J.load_token(path)
        check("load_token refuses a folder others can enter", False)
    except SystemExit:
        check("load_token refuses a folder others can enter", True)
    os.chmod(os.path.dirname(path), 0o700)
    check("load_token returns a good token (and the selftest never uses a real one)", J.load_token(path) == FAKE)

    # ---- masking and scans
    sink = io.StringIO()
    out = J.Redactor(sink, FAKE)
    out.write("before " + FAKE + " after")
    check("the output stream says <token> where the token would be", sink.getvalue() == "before <token> after", sink.getvalue())
    leak = os.path.join(root, "leak.txt")
    J.write_text(leak, "x " + FAKE)
    clean = os.path.join(root, "clean.txt")
    J.write_text(clean, "nothing")
    check("the scan finds the token in a file and in a folder, and only there",
          J.token_in([root], FAKE) and J.token_in([clean], FAKE) == [] and J.token_in([leak], FAKE) == [leak])
    J.write_text(os.path.join(run, "volee-env.txt"), "HOME\nPATH\nCLAUDE_CONFIG_DIR\nTMUX\n")

    class Fake:
        workdir = run
    check("the environment record is names only", N.environment_names(Fake) == ["HOME", "PATH", "CLAUDE_CONFIG_DIR", "TMUX"])
    check("the multiplexer variables are named", N.mux_variables(["HOME", "TMUX", "REX_BLOCK", "ZELLIJ_X", "PATH"]) == ["REX_BLOCK", "TMUX", "ZELLIJ_X"])
    check("a token in the environment names or values would be found: the harness environment drops it",
          "CLAUDE_CODE_OAUTH_TOKEN" in J.DROPPED and "CLAUDE_CODE_OAUTH_TOKEN" not in J.clean_environment())

    # ---- first start, daemon key, guard
    fresh = os.path.join(root, "fresh")
    os.makedirs(fresh)
    J.write_claude_json(fresh, ["/a/b", "/c"])
    data = json.load(open(os.path.join(fresh, ".claude.json")))
    check(".claude.json: onboarding done, a theme, the folders trusted",
          data["hasCompletedOnboarding"] is True and data["theme"] and all(
              data["projects"][p]["hasTrustDialogAccepted"] for p in ("/a/b", "/c")), data)
    J.write_claude_json(fresh, ["/d"])
    data = json.load(open(os.path.join(fresh, ".claude.json")))
    check("a second write merges and keeps what was there", set(data["projects"]) == {"/a/b", "/c", "/d"})
    check("the daemon key is the first 8 hex digits of sha256(directory)",
          len(J.daemon_key(config)) == 8 and J.daemon_key(config) != J.REAL_DAEMON_KEY and J.daemon_key("/x") == J.daemon_key("/x"))
    guard = J.Guard()
    guard.done.set()
    check("the guard reads the daemons of the person's account without error", isinstance(guard.daemons_of_real_account(), set))
    check("it is stable between two reads (nothing changed)", guard.daemons_of_real_account() == guard.real_daemons)

    failed = results.count(False)
    print("harness-selftest: {}/{} checks passed".format(len(results) - failed, len(results)))
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
