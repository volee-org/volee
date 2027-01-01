# 0088. Code is coloured after the first paint, with the colours of the theme

- Status: Accepted. Fills the limit on syntax colours of
  [0086](0086-the-work-is-read-as-a-pull-request.md), which 0.33.0 shipped without.
- Date: 2027-01-01

## Context

The review window of 0.33.0 shows a diff with added and removed lines and the words that
changed, and no syntax colours. The person reads diffs with delta today, which has them:
without them the window is a step back. The plan of 0.33.0 (piece R14) set three rules:
never before the first paint, plain when in doubt, the colours of the theme. It compared
the libraries from their pages and measured nothing. This decision measures them.

### What was measured, and how

A crate outside the workspace, with the release profile of volee (`codegen-units = 1`,
`lto = "thin"`, `strip = true`), one feature per library, each built from nothing in a
target folder of its own with Rust 1.99.1 on an Apple M1 Max. Other agents were building
on the machine (load average 16 to 22): the times are on the slow side, and each is the
best of several runs.

- **Added to the binary**: the size of the release binary minus the size of the same
  program with no library (373,840 bytes).
- **Added to the build**: the time of `cargo build` from nothing, release and debug,
  minus that of the program with no library (2.5 s and 0.3 s).
- **Load**: the time to have the grammars ready to colour, in the release binary.
- **A screen**: 60 lines coloured, the first time in the process ("cold", which pays for
  the regular expressions compiled when first used) and then the best of 20 ("warm").
- **A file**: 5,000 lines coloured from the first to the last, best of 5. The Rust file is
  5,000 lines of this repository; the TypeScript file is 5,000 lines of made-up code
  (classes, generics, template strings, comments over several lines).
- **Rust 1.90**: `cargo +1.90 check --locked`. **Linux**: `cargo check --target
  x86_64-unknown-linux-gnu` with zig 0.15 as the C compiler, the way `just check-linux`
  does it.
- **Licences and advisories**: `cargo deny check` with the `deny.toml` of volee.

| | `syntect` alone, pure Rust (`default-fancy`) | `syntect` alone, Oniguruma (`default-onig`) | `syntect` + `two-face`, pure Rust | `syntect` + `two-face`, Oniguruma | `tree-sitter-highlight` + six grammars |
| --- | --- | --- | --- | --- | --- |
| Versions | 5.3.0 | 5.3.0 | 5.3.0, 0.5.3 | 5.3.0, 0.5.3 | 0.27.3; Rust 0.24.2, TypeScript and TSX 0.23.2, Python 0.25.0, Go 0.25.0, TOML 0.7.0 |
| Licences of the crates | MIT and others of the list | the same | MIT or Apache-2.0 | the same | MIT |
| `cargo deny` with volee's rules | licences pass; two advisories (bincode and yaml-rust, unmaintained) | the same | licences pass; one advisory (bincode, unmaintained) | the same | passes |
| Rust 1.90 | builds | builds | builds | builds | builds |
| A C compiler | no | yes (the Oniguruma library) | no | yes | yes (each grammar is generated C) |
| The Linux check with zig | passes | passes | passes | passes | passes |
| Languages as it comes | 75: no TypeScript, TSX, TOML, Kotlin, Swift | 75, the same | 221, with TypeScript, TSX, TOML, Kotlin, Swift, Zig, Dockerfile | 228 | 6, one crate per language |
| Added to the binary | 1.95 MB | 1.00 MB | **2.56 MB** | 1.65 MB | 6.09 MB |
| Added to a build from nothing, release / debug | 15.2 s / 6.9 s | 12.2 s / 7.2 s | **9.9 s / 4.3 s** | 9.2 s / 6.3 s | 10.6 s / 3.7 s |
| Load | 1.2 ms | 1.4 ms | **3.0 ms** | 2.8 ms | 65 ms (six queries compiled) |
| Rust: a screen, cold / warm | 28.8 ms / 3.3 ms | 4.9 ms / 1.1 ms | **29.7 ms / 3.5 ms** | 5.0 ms / 1.2 ms | 0.8 ms / 0.3 ms |
| Rust: 5,000 lines | 311 ms | 105 ms | **328 ms** | 115 ms | 27 ms |
| TypeScript: a screen, cold / warm | not known | not known | **316 ms / 13.4 ms** | 25.7 ms / 3.4 ms | 0.5 ms / 0.3 ms |
| TypeScript: 5,000 lines | not known | not known | **1,218 ms** | 321 ms | 29 ms |
| 60 lines of 1,000 bytes, Rust / TypeScript | | | **160 ms / 503 ms** | 76 ms / 139 ms | 18 ms / 45 ms |
| 60 lines of 4,096 bytes, Rust / TypeScript | | | **655 ms / 1,976 ms** | 310 ms / 546 ms | 72 ms / 77 ms |

With `two-face` the features of `syntect` are `parsing` and `regex-fancy` only, which
leaves out the themes, the HTML output and the YAML loader of `default-fancy`: this is why
it builds faster than `syntect` alone and has one advisory less.

The others, from their pages on crates.io on 2027-01-01, not built:

| Library | Why it is out |
| --- | --- |
| `inkjet` 0.11.1 (MIT or Apache-2.0) | over seventy tree-sitter grammars built as C in every build; no release since 2024-09-15 |
| `lumis` 0.19.12 (MIT) | asks for Rust 1.95, above the 1.90 of volee |
| `tree-sitter-language-pack` 2.4.0 (MIT) | downloads its parsers when first used: volee touches no network to colour |
| `syntastica` 0.6.1 (MPL-2.0, which is in volee's list, unlike what the plan said) | tree-sitter and its C grammars again, with no release since 2025-06-19: nothing it has over `tree-sitter-highlight` is asked here |
| `giallo` 0.6.0 (EUPL-1.2) | its licence is not in volee's list |

Three facts the plan did not have:

- **The binary grows by 2.56 MB, not by about 1 MB.** The installed volee 0.33.0 is
  29.7 MB: 8.6 % more.
- **A C compiler is already needed** to build volee (SQLite is built from source), and
  the Linux check with zig passes for the three families. "Pure Rust" is therefore not
  about the build: it is about what reads text that agents wrote. Oniguruma is a C
  library whose repository has been archived since 2025-04-24.
- **`syntect` reads its packed grammars with `bincode` 1.3.3**, which its authors have
  stopped maintaining (RUSTSEC-2025-0141, "unmaintained", not a vulnerability). volee's
  rules refuse it unless it is named.

## Decision

1. **`syntect` with its pure Rust engine (`parsing`, `regex-fancy`) and the grammars of
   `two-face`.** What decides is the languages: volee reads the work of agents in any
   repository, and 221 grammars for 2.56 MB beat six for 6.09 MB, with one more crate,
   one more C build and one more query to keep for every language added. These are the
   grammars of bat and delta, so a file is coloured as the person's own tools colour
   it. tree-sitter is ten to forty times faster, and that speed buys nothing here: the
   colours are computed beside the drawing (point 3), so a slow colouring is late and
   never in the way, and a screen of lines takes 4 to 13 ms once warm. Oniguruma is
   three to four times faster and 0.9 MB lighter than the pure Rust engine, and loses for
   being unmaintained C that would read what agents wrote.
2. **The advisory on `bincode` is named in `deny.toml`**, with its reason: it decodes
   only the grammars compiled into volee, never anything read at run time.
3. **A thread, not a slice of work per frame.** The window draws the diff plain at once,
   as in 0.33.0, and asks for the colours of the file; one thread that lives as long as
   the program colours it, the newest file asked first, and the drawing picks the result
   up at a later frame. While a file waits the window asks for a frame clock, as
   anything that moves on screen does. A slice per frame would need the colouring to be
   cut in pieces of a few milliseconds, and the measures say a piece cannot be bounded:
   the first TypeScript line of a process costs 316 ms, when its regular expressions
   are compiled. On a thread that cost is paid where nobody waits, and the grammars are
   loaded there too.
4. **Kept per content.** The colours of a file are kept under a digest of its name and
   of the lines of its diff, for the last 48 files: scrolling, changing file and coming
   back, closing the window and opening it again never colour twice.
5. **The state of what spans several lines is right, or the line is plain.** A diff
   shows some lines of a file, and a hunk may start inside a comment or a string. So:
   - The new side is coloured from the first line of the file. The thread reads the file
     in the worktree of the agent, checks that every line the diff shows is in it at
     its number, and colours it from line 1 to the last line shown. It keeps nothing of
     the file but the colours of the lines the diff shows. A file that is not there, or
     that does not agree with the diff, is not used.
   - The old side starts each hunk in the state the new side has there, since the lines
     before the first hunk are the same in both files. It stays in step as long as both
     sides leave a hunk in the same state; once they do not, the old lines of the hunks
     after it are plain.
   - Without the file, a diff is coloured only when it is one run of lines from
     line 1 with no gap, which is the whole of an added or a deleted file. Any other is
     plain and says so: half a file in colours would say nothing of why the other half
     has none.
   - The demonstration has no worktree: its made-up files are coloured from the lines
     their diff shows, put at their numbers.
   - A type of the project has the ink of a type where the grammar names it: everywhere
     in TypeScript, and in Python where it annotates a parameter or a result. The grammar
     of Rust names a type only where it is declared, and leaves it a plain word anywhere
     else (`id: OrderId`, `-> Money`, `Kind::Refund`): there volee follows the rule of the
     language, and a name that begins with a capital and has a small letter, in what the
     grammar left plain, is drawn as a type. A constant, all in capitals, is not. An
     unchanged line has the same inks as a changed one, on a dimmer text, each at 4.5
     to 1 on its ground.
6. **Plain when in doubt**, with one word in the first line of the diff:

   | The word | When | From the measures |
   | --- | --- | --- |
   | `plain: unknown language` | no grammar for its name | |
   | `plain: large file` | the last line shown is after line 5,000 | 5,000 lines of TypeScript take 1.2 s on a loaded machine |
   | `plain: long line` | a line of more than 1,000 bytes among those coloured | a line costs by its bytes: 8 ms for 1,000 bytes of TypeScript, and nobody reads such a line |
   | `plain: slow to color` | more than 2 seconds | above the slowest file the two other limits let in |
   | `plain: file not at hand` | the file could not be read or does not agree with the diff, and the diff is not one run of lines from line 1 | |
   | `plain: not understood` | the grammar failed on a line | |

   A line the daemon cut for its length (4,096 bytes) counts as a long line. The word
   is written after the counts of the file; on a narrow screen it takes the place of
   the name of the next file.
7. **The colours are those of the theme.** Seven kinds of token are mapped to the roles
   of the palette, never to a theme of the library: keywords to the section colour
   (mauve), strings to green, numbers and constants to orange, functions to blue, types
   to yellow, tags, keys and attributes to the selection colour (lavender), comments to
   the dim text, in italics. A grammar decides what is what: Rust's own types (`u32`)
   are keywords for it. Red is not used: it is for who waits and for what failed, and for the
   removed lines. The rest of a line keeps the colour it has today.
8. **Readable on every ground.** A colour is drawn as the theme gives it when its
   contrast with the ground of the line is at least 4.5 to 1 (the WCAG level AA for body
   text); otherwise it is moved toward white on a dark theme and toward black on a light
   one until it is, which keeps its hue. A test walks every shipped theme and fails
   under 4.5 on the plain, added and removed grounds. The words that changed keep the
   text colour of the theme, bold, on their stronger ground, as in 0.33.0: that ground
   leaves the text itself between 3.2 and 7.4 to 1, so no colour can be promised on it,
   and the test holds 3.0 there (the WCAG level for bold and large text).
9. **A theme without RGB colours stays as it was.** When the theme follows the colours
   of the terminal, volee cannot compute a ground: added and removed lines are told by
   the colour of their text, so they keep it, and only the unchanged lines are coloured,
   with the terminal's own colours.
10. **`delta.*` stays for the person's own tool** on `D`: volee reads none of it.
11. **The same rule for the lines a work added and removed**, `+212 −18`, wherever volee
    writes them: the cards, the list, the box under the rail, the window of an agent, the
    result of an action, finished work and its files, Messages, the tree and the frame of
    the review window. One type writes them (`draw::Counts`) and chooses their color, on
    the ground they are on, at 4.5 to 1 as in point 8; a test walks every shipped theme
    on the plain ground and on the ground of a selected line. No screen formats these
    numbers itself, and a test reads the sources to keep it so. A screen that draws its
    line as text gives the numbers it wrote and only those are colored: a sentence of an
    agent, a line of a diff or "3 more" is never taken for a count. What was added is
    green. A count of zero and the rest of the line keep their tone. `dirty` becomes
    `not committed`, the words volee has for it everywhere else.

    **What was removed is red, and this is the one exception to a rule.**
    [ADR 0071](0071-the-tree-is-the-only-screen.md), point 13, keeps red for who waits
    and for what failed, so that red on a screen is always somebody to answer. The person
    asked for the removed count in red, as git and every review tool write it. It is
    therefore a red of its own: the red of the theme taken 45 % of the way to the
    secondary text, never bold, never a ground, a frame, a name or a mark, and always a
    number after `−`. The red of who waits stays the only full red of a card, and a test
    holds that the two differ on every shipped theme. This replaces that sentence of ADR
    0071 for these counts and nothing else. It is one constant (`REMOVED` in
    `draw/counts.rs`): set to none, what was removed keeps the tone of its line
    everywhere, and the rule stands whole again.

## Consequences

- The window reads like delta for 221 languages, in the colours of the theme of volee.
- The binary is 2.56 MB larger and a build from nothing about 10 s longer.
- `THIRD-PARTY-NOTICES.md` names the grammars and their licences.
- `deny.toml` names one more advisory. If `syntect` stays on `bincode`, or stops being
  released (its last release is of 2025-09-27), this choice is to be made again.
- The interface reads a file of the worktree it shows the diff of. It reads it only to
  know where comments and strings start, shows and keeps nothing of it, and the daemon is
  not asked. A diff whose worktree is gone is coloured only where its hunks start at
  line 1.
- The first TypeScript file of a session is plain for a third of a second (in a release
  build; several seconds in a debug build, where the first file of a language may pass
  the time limit and stay plain).
- In tests the colours are computed in the drawing, with no thread and no time limit, so
  that a snapshot is the same on every machine.
- Two files are added to the demonstration: one in Rust, whose change starts a comment
  of several lines, and one in a language volee has no grammar for.

## Alternatives considered

- **`tree-sitter-highlight`**: the fastest by far and the best maintained, with no
  advisory. Six languages for 6.09 MB, and every other one is a crate, its C, its query
  and its notice. It recovers from text it does not understand, which would colour a
  hunk with a guess: the rule here is right or plain.
- **Oniguruma under `syntect`**: faster and lighter, measured above. Unmaintained C.
- **Colour each hunk as if it started outside everything**, as delta does: simple, and
  wrong in a comment or a string of several lines, with no way to know it from the hunk.
- **Ask the daemon for the whole file** (`change.file` with every line around): the
  exact commits and the old file too, at the price of a second call per file and of
  the whole file on the socket. Worth doing if reading the worktree proves wrong too
  often; nothing in this decision closes it. What it would cost: `change.file` gives a
  diff cut at 2,000 lines and 4,096 bytes a line, so a new call, or a new field of this
  one, would carry up to 5,000 lines of each side (the limit of point 6), some hundreds
  of kilobytes for a large file where a diff is a few; the daemon would run `git show`
  twice more per file opened, and the protocol, the daemon and the interface change
  together, with a daemon of the version before that does not know the call. What it
  would give: the old side right in every hunk, not only while both sides stay in
  step, and colours for a diff whose worktree is gone or has moved on.
- **A slice of work per frame**: see point 3.
- **Plain in this version too**: what 0.33.0 did.
