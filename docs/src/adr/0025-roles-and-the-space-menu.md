# 0025. Roles you can link, and the menu `space` opens

- Status: Accepted
- Date: 2026-12-17

## Context

The rail grouped sessions by where they ran (terminal, background), which says
nothing about what they are for. A session started by hand in a terminal, with
nobody above it, stayed lost in a group, and nothing let the person say "this
one is a worker of that lead". Keys had piled up as capital letters (`+`, `x`,
`X`, `S`, `T`, `D`) that created, closed or ended things in one stroke, and a
letter was sometimes two things (`a` is *allow always* on a permission).

## Decision

- **A role is a fact of volee**: lead, coordinator of a mission, worker (of a
  lead or of a mission), or alone. It lives in `roles.json` of the state
  directory, next to what volee launched. The registry of rex-cockpit is read
  when it exists (`VOLEE_AGENT_REGISTRY` overrides) and never written. Priority:
  registry, then what volee launched, then what the person linked. *Alone*
  written by the person is a choice, not an absence.
- **Linking types nothing and moves nothing** in the session. `L` or
  `space a a` opens a window of numbered choices; `volee link` does it from a
  script; the daemon method is `roles.link`. It works for any AI.
- **The rail ranks by role**: LEADS, MISSIONS, ON THEIR OWN. Where a session
  runs is a label. A band counts the sessions with no role.
- **Letters alone are undone at once; the rest is a word in a menu.** `space`
  opens a menu with a help line per entry, in the bottom right, with groups
  (`a` agents, `g` git, `u` interface, `s` search). `+`, `x`, `X`, `S`, `T`,
  `D` leave the top level. A key has one meaning in one place: `a` stays *allow
  always*, linking is `L` and `space a a`.
- **The menu is data** (`leader.rs`): the key sequence printed on a screen
  ("press `space a w`") is read from it, so changing a key changes every screen
  that names it. The four base gestures (`gestures.rs`) are `↵` open, `y`/`n`
  answer, `L` link, `space` the menu.

Not decided here, and not built: telling a linked session its role (it would
use the hook answer of the next prompt, never a typed message).

## Consequences

- The keys of 0.18 for these actions change; the docs and the in-app help say
  the new ones.
- Every screen that names an action goes through `leader::sequence`, so a test
  fails if the menu and the text drift apart.
