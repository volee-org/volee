# 0009. Lua for configuration and rules

- Status: Accepted
- Date: 2026-11-22

## Context

volee gives each finished change a risk level, and the level picks how it is
reviewed and whether it may be merged without the person. People need
readable settings by default and a function for the special case. A
repository may bring rules of its own, and so may the person. A rules file is
code, so what it can do and what happens when it is broken have to be
decided.

## Decision

- **A crate of its own, `volee-rules`**, that depends on no other volee crate.
  Rust owns the facts (typed `Change`, `FinishedFacts`) and the effects; Lua
  only decides.
- **Lua 5.4, vendored, through `mlua`.**
- **A rules file returns a table** of settings (`sensitive_paths`,
  `migration_paths`, `dependency_paths`, `size`, `review`, `auto_merge`,
  `held_question_timeout`, `editors`) and optional functions (`risk`,
  `review`, `auto_merge`, `finished`). What is missing is computed in Rust, so
  most people write no Lua. An unknown key is a warning, a wrong type an
  error.
- **Two files**: `<repository>/.volee/rules.lua`, then `<config dir>/rules.lua`
  of the person. Scalars and functions replace, tables of settings merge key
  by key, lists replace. The personal file receives what was merged so far, to
  extend it.
- **A repository cannot weaken the person's rules.** Unless the person trusts
  it (`trust_repo_rules`, or `trusted_repos`), the risk is the higher of the
  two answers, `auto_merge` is the personal file's alone, and `editors` of a
  repository are ignored whatever the trust: an editor is a command line that
  runs at a key press.
- **Sandbox.** `table`, `string`, `utf8`, `math` and the time functions of
  `os`. No `io`, `package`, `require`, `debug`, `coroutine`, loaders or
  bytecode. Each call has an instruction limit (10 million), a time limit
  (500 ms) and a memory ceiling (16 MiB). The limits belong to the Rust code,
  not to the file.
- **Failure is safe and loud.** A file that does not load makes every answer
  the safest one (high risk, no automatic merge, at least two reviewers) with
  the built-in settings, so a broken file cannot half apply. A function that
  fails makes its own answer the safest, except `finished`, which falls back
  to the built-in rule: a card too many costs less than a missed one. Errors
  carry file and line.
- **High risk is never merged automatically**, whatever a file returns.
- **A small versioned API**: `volee.api`, `volee.glob`, `volee.touches`,
  `volee.settings()` and `volee.default.risk|review|auto_merge`.
- **`config.lua` is data**, read by the same sandbox: a function in it is an
  error. It applies to the machine and no repository can supply it, so a
  repository's file never reaches ports, paths or commands of the daemon.

## Consequences

- Most adjustments are a readable table; a function is there for the rest.
  The same change can need different care for two people.
- Lua is compiled from C: a build needs a C compiler, as SQLite already does.
- The VM hook cannot interrupt a single C function: a pathological pattern in
  `string.find` can run past the time budget.

## Alternatives considered

- **Luau.** A built-in sandbox, but less familiar, built from C++, with the
  same blind spot on long C functions.
- **Starlark, Rhai or a declarative format.** Safer by construction; a
  declarative format cannot express "documentation only is low risk unless a
  migration is present", and the settings table already is the declarative
  path.
- **Degrading only the broken file.** Would silently drop the person's
  stricter rules.
