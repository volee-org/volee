"""What `choice.py` leaves out, on invented changes. Starts nothing: `python3 journeys/choice_selftest.py`."""
import sys

import choice as C
import run

NAMES = ["cli", "mission", "birds", "drones", "sound"]
SCRIPTS = {name: {name + ".py", "common.py"} for name in NAMES}
SCRIPTS["drones"].add("ours.py")

CODE = "fn a() {}\n\n#[cfg(test)]\nmod tests {\n    fn one() {}\n}\n"
LOCK = 'name = "volee-git"\nversion = "0.30.0"\n\nname = "serde"\nversion = "1.0.1"\n'
TOML = ('[workspace.package]\nversion = "0.30.0"\n\n'
        'volee-git = { path = "crates/volee-git", version = "0.30.0" }\nserde = { version = "1.0" }\n')


def played(*changes):
    """The journeys chosen with only `cli` in ALWAYS, sorted."""
    kept, C.ALWAYS = C.ALWAYS, {"does it": ["cli"]}
    try:
        return sorted(C.choose(changes, NAMES, ["mission"], SCRIPTS))
    finally:
        C.ALWAYS = kept


def main():
    always, everything = ["cli", "mission"], sorted(NAMES)
    real = [name for name in run.JOURNEYS if not run.needs_rex(name)]
    named = [name for names in C.ALWAYS.values() for name in names]
    checks = [
        ("nothing changed: what is always played", played() == always),
        ("a page changes nothing", played(("docs/src/guide/a.md", None, None)) == always),
        ("nor a test, nor its picture", played(
            ("crates/volee-tui/src/again/tests.rs", "a", "b"), ("crates/volee-git/tests/x.rs", "a", "b"),
            ("crates/volee-tui/src/snapshots/a.snap", None, None)) == always),
        ("nor the tests at the end of a file",
         played(("crates/volee-git/src/lib.rs", CODE, CODE.replace("one", "two"))) == always),
        ("the code above them asks for everything",
         played(("crates/volee-git/src/lib.rs", CODE, CODE.replace("fn a", "fn b"))) == everything),
        ("and the code below them", played(
            ("crates/volee-git/src/lib.rs", CODE, CODE + "fn c() {}\n")) == everything),
        ("a new file asks for everything", played(("crates/volee-x/src/lib.rs", None, "a")) == everything),
        ("a file removed too", played(("crates/volee-x/src/lib.rs", "a", None)) == everything),
        ("and a file nobody knows", played(("something", None, None)) == everything),
        ("a text the program holds is no page",
         played(("crates/volee-config/src/example.lua", None, None)) == everything),
        ("nor is a page inside a crate", played(("crates/volee-cli/src/a.md", None, None)) == everything),
        ("the version of volee is nothing", played(
            ("Cargo.lock", LOCK, LOCK.replace("0.30.0", "0.30.1")),
            ("Cargo.toml", TOML, TOML.replace("0.30.0", "0.30.1"))) == always),
        ("a dependency is everything", played(
            ("Cargo.lock", LOCK, LOCK.replace("1.0.1", "1.0.2"))) == everything),
        ("in Cargo.toml too", played(
            ("Cargo.toml", TOML, TOML.replace('"1.0"', '"1.1"'))) == everything),
        ("the script of a journey plays it",
         played(("journeys/birds.py", "a", "b")) == sorted(always + ["birds"])),
        ("a script others import plays those",
         played(("journeys/ours.py", "a", "b")) == sorted(always + ["drones"])),
        ("the runner plays everything", played(("journeys/run.py", "a", "b")) == everything),
        ("one page does not hide the code beside it", played(
            ("docs/a.md", None, None), ("crates/volee-git/src/lib.rs", "a", "b")) == everything),
        ("each journey always played exists", set(named) <= set(real)),
        ("and is named once", len(named) == len(set(named))),
        ("a journey is made of what its imports import",
         {"journey.py", "common.py", "worktree_fixture.py"} <= C.scripts_of(["closed-left"])["closed-left"]),
    ]
    for what, passed in checks:
        print("{} {}".format("PASS" if passed else "FAIL", what))
    return 0 if all(passed for _, passed in checks) else 1


if __name__ == "__main__":
    sys.exit(main())
