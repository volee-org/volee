# Audit of the current documentation

Read in full on `main` at `9f2923fa7` (0.26.0), and compared with the branches
of 0.27.0 to 0.30.0. 0.27.0 is out since (`d27c5f8ed`): its line below is true today. The errors of fact, with their proof, are in
[facts.md](facts.md), section 1; here they are cited as "F" and their line.

This is a reading by one person who knows the code, not a test with beginners.
What follows about a beginner is a judgement to check with real ones.

## What gets most in a beginner's way

1. **Nothing answers "is it safe to install this?"** It is the first question
   about a tool that watches agents, changes Claude Code's settings and runs
   programs. The answers exist, but in SECURITY.md, which the site links to only
   from the contributing page, and scattered in the guide. SECURITY.md itself has
   four sentences that are out of date (F1, F2, F9, F11).
2. **The strongest promises are a little too strong.** "The daemon never starts
   an agent", "nothing leaves your machine but...", "volee never deletes
   branches". A reader who finds one exception stops believing the rest. The
   real rules are good enough to be told with their exceptions.
3. **The words come before the need.** Lead, coordinator, worker, mission,
   action, version, base, drone, rail: most are met on the first pages, before
   one agent has been seen. One agent and one question need none of them.
4. **The first success is hard to reach.** Getting started describes the whole
   setup, every key and every case, for about 120 lines before "See it work". The
   warning that decides whether the trial works (in Claude Code's `auto` mode no
   permission reaches volee) comes near the end.
5. **`interface.md` is the whole product in one page**: 971 lines, 36 sections.
   It is a reference, but the menu offers it as reading.
6. **The same thing is told four times.** README, introduction, tour and getting
   started each present volee, with the same pictures. None is clearly the
   start.
7. **The menu is mostly decisions.** 66 of the 88 entries of `SUMMARY.md` are
   design records. They are folded, but the search mixes them with the guide.
8. **The guide speaks to its authors**: links to decisions inside sentences,
   "up to 0.22.0", names of source files (`gestures.rs`, `leader.rs`). A
   beginner cannot tell what they may skip.
9. **What it costs is not said in one place.** Descriptions use the reader's
   Claude account from the first agent; reviews too, unless the guided start
   wrote otherwise (F15).
10. **Leaving is hidden.** Uninstalling is the last section of a long page, and it
    is not complete (F14). A clear way out makes people try.

What is good, and must survive: `volee demo`, which shows everything with
nothing to install around it; short sentences, no marketing; every claim of the
guide close to the behaviour; tables of keys; the honest "What volee trusts" of
SECURITY.md; pictures recorded on the real interface with invented agents.

## Page by page

Verdicts: **keep** (correct the lines cited), **rewrite** (same subject, new
text), **cut** (shorten, move the rest), **merge**, **delete**.

### Start

| Page | For whom, to do what | Right | Wrong or old | Missing | Too long, or twice | Verdict |
| --- | --- | --- | --- | --- | --- | --- |
| `introduction.md` (68) | Anyone: what is this? | The problem (attention), the list of what you get | F3, F4, F5 | Who it is not for; one agent as an example; safety | "How it works" is an architecture page in small | **Rewrite** as the home page |
| `guide/tour.md` (179) | A curious reader, before installing | Nine steps, one picture each; a good order | Keys and screens change with 0.27.0 and 0.30.0 | A text version of what each picture shows | Its seven pictures are all in the README too | **Merge** into the interactive demo and first steps, after 0.30.0 |
| `guide/installation.md` (192) | Someone who decided | Requirements, archives, where files are | F12, F14 | What the script does to the machine, before the command; what the settings of Claude Code look like after | "Going back to an older version" (30 lines) and "Test the installer without a release" are for few people | **Cut** in three: install; update and go back; uninstall. The trial installer goes to contributing |
| `guide/getting-started.md` (192) | First run | Precise, and true of the guided start | F15; steps numbered "1 of 4" to "4 of 4", then "5 of 5" | One short path: open, connect, see an agent, answer one question | About 120 lines of setup before the first result | **Rewrite**: a 5 minute path; the detail of the setup becomes a reference page |
| `guide/concepts.md` (207) | Someone who meets a word on screen | Complete and exact definitions | Nothing false found | A picture of who works for whom; the order to learn the words in | Versions, one branch per mission and drones are advanced | **Rewrite** in two levels: five words to start, then the rest |

### Using volee

| Page | For whom, to do what | Right | Wrong or old | Missing | Too long, or twice | Verdict |
| --- | --- | --- | --- | --- | --- | --- |
| `guide/interface.md` (971) | A regular user who looks for a key or a case | Very complete. Line 278 is right where environment.md is wrong (F8) | Changes with 0.27.0, 0.28.0 and 0.30.0: views `1` to `5`, "For you", the live view | Pages by task: answer, launch, read, merge, tidy | Everything; 16 links to decisions; a source file name | **Rewrite** as pages by task, plus one reference of keys. After 0.30.0 |
| `guide/decisions.md` (141) | Someone with a request waiting | The clearest page of the guide; says what each answer does | Keys change with 0.30.0 | What happens with no answer, in one table (facts, section 6) | Some overlap with interface.md | **Keep** the content, redo the keys after 0.30.0 |
| `guide/birds.md` (157) | Someone who saw birds appear | Complete | Rewritten by 0.29.0 | Nothing | Detail of the film and of large teams | **Keep** the text of 0.29.0, shorter |
| `guide/multiplexers.md` (110) | Users of Rex, tmux, tuios, herdr | Says that none is needed | Nothing false found | A table: what each one adds | How a pane is found: architecture | **Cut** |
| `guide/troubleshooting.md` (166) | Something does not work, or a doubt | Real cases, with the way out | F9 (line 48); line 147 is where descriptions are explained best | A first step for every case (`volee doctor`) | The "Questions" at the end are security and cost: they belong in front | **Cut**: problems stay; questions feed the security page |

### Reference

| Page | For whom, to do what | Right | Wrong or old | Missing | Too long, or twice | Verdict |
| --- | --- | --- | --- | --- | --- | --- |
| `guide/configuration.md` (357) | Someone who changes a setting | One section per key, with defaults | F13 | The settings most people change, first. 0.28.0 adds `settings.json` and changes when things apply | Sound takes 60 lines | **Keep**, move to the reference, correct with 0.28.0 |
| `guide/cli.md` (415) | People and agents who script | Every command | Nothing false found | A split between what a person types and what agents run | "Writing, resuming, tidying" (120 lines) is mostly for agents | **Keep**, move to the reference, split in two |
| `reference/rules.md` (254) | Someone who writes rules | A realistic file at the end; trust explained | Nothing false found | Three small recipes before the full list | No | **Keep**, add recipes |
| `reference/themes.md` (39) | Someone who picks colours | Short, licences given | Nothing false found | A picture of the themes | No | **Keep** |
| `reference/mcp.md` (59) | Users of another AI | Short; says how far trust goes | Nothing false found | That this is all another AI can do (facts, section 8) | No | **Keep**, and link it from a page "Other AIs" |
| `reference/environment.md` (87) | Advanced users | Complete list | F8 | Which ones are for trials only | The external registry names a private format few readers have | **Keep**, correct, fold the registry |

### Inside volee

| Page | For whom, to do what | Right | Wrong or old | Missing | Too long, or twice | Verdict |
| --- | --- | --- | --- | --- | --- | --- |
| `architecture/overview.md` (99) | A contributor, or a careful reader | The principles are the soul of the project | F3, F10 | The programs volee runs, in the diagram: they are what leaves the machine | No | **Rewrite** the diagram and the first principle, keep the rest |
| `architecture/daemon.md` (208) | Contributors | Precise | Nothing false found besides F3 | No | No | **Keep** |
| `architecture/claude-code.md` (91) | Contributors | The best account of the hooks | F10 | No | No | **Keep** |
| `architecture/git.md` (155) | Contributors, and who asks "what does it do to my repository?" | Delivery evidence, well explained | F6, F7 | No | No | **Keep**, correct; its answer for users goes to the security page |
| `adr/` (64 decisions, index, template) | Contributors | A rare and valuable trace of why | Several say things that later ones replace; the index says so | A way in by subject: the index is by number only | 66 menu entries | **Keep the files and their addresses**, show only the index in the menu, group it by subject. No link to a decision inside a user page |
| `project/roadmap.md` (20) | Someone who wants to know what will come | Short, promises nothing | F9 (line 7) | No | No | **Keep**, correct |
| `project/contributing.md` | Contributors | Includes CONTRIBUTING.md: one source | No | No | No | **Keep** |

### Outside the site

| File | Right | Wrong or old | Verdict |
| --- | --- | --- | --- |
| `README.md` | Clear first sentence; one command; dark and light logo | F3 (line 104). Its table of keys and most of its seven pictures are wrong as soon as 0.30.0 is out | **Rewrite**, a third of the length: what it is, one picture, install, what it does to your machine, link to the site. After 0.30.0 for the picture and the keys |
| `SECURITY.md` | Reporting, and "What volee trusts": frank and precise | F1, F2, F3, F9, F11 | **Correct soon**: people read it before anything else, and no coming version touches it. It stays the source for reporting; the site gets a readable page that says the same |
| `CONTRIBUTING.md` | Complete, tools explained | Nothing false found | **Keep** |
| `AGENTS.md` | Not for readers of the site | "hooks over `http`" | One word to correct |
| `docs/book.toml` | Simple; edit link; folding | mermaid is loaded on every page, for one page that uses it | Depends on the choice of tool, not made here |
| `docs/theme` | Works in light and dark; no font or script from elsewhere by default: **the site does not track its readers, worth saying** | `index.hbs` is a whole copy of mdBook's template (366 lines) to follow at each update. No social preview (`og:` tags), no answer to `prefers-reduced-motion` | Same |
| `docs/src/images/tour` | Made by scripts, so they can be made again | Eight GIFs, 5.7 MB. They cannot be paused, and they loop beside text one must read | Replace by the demo, or by video with controls and a still picture |
| `assets/brand` | A clear idea (seven birds in a V, the lead in mauve), rules of use, light and dark files, icon, social preview | Smooth shapes, while the birds of the interface are pixels: two families | Input for the logo work. The V, the seven birds and the mauve lead are worth keeping |
| `.github/workflows/docs.yml` | Actions pinned by digest, few rights; adds the API reference under `/api` | Runs at each change of `crates/**` because of the API. The API is of little use to a reader: these crates are not published | Keep the principle. **Publishing starts from `main` only**, so a new site cannot appear by accident before its merge. A second language, a demo and a link check would go here |

Two constraints for whatever comes next: addresses already shared (`guide/*.html`,
`adr/*.html`, `api/`) need a redirect, and the site lives under `/volee/`, not at
the root of a domain.

## What versions 0.27.0 to 0.30.0 change

Read at `be1921434`, `6bc307493`, `796944bff` and `fb954c433`. The first three
contain one another; 0.30.0 does not contain them yet, so its guide is to come.

| Version | For the reader | Pages it changes |
| --- | --- | --- |
| 0.27.0 | Opening an agent reads; `i` writes to it; `ctrl+q` goes back to reading, then closes. `f2` becomes `n`. | interface (+142 lines), tour, getting started, configuration, multiplexers, README, one GIF |
| 0.28.0 | A window of settings (`,`), `volee config ls`, `set`, `reset`, a new `settings.json`; the settings of one agent (`volee tune`); renaming a mission; agents share work in parallel, not more than three without a yes | interface (+277 with 0.27.0), configuration, command line, concepts, architecture |
| 0.29.0 | The birds: one great oak, the lead on top, places that do not move | birds (rewritten), its GIF |
| 0.30.0 | **One screen** (ADR 0071). The tree is always there; `v` makes it a list; Messages, Journal and Worktrees are windows opened over it with `M`, `J`, `W`. The views `1` to `5` and the column "For you" go away. A digit chooses, Enter sends, `u` takes back for 5 s; `y` on a card no longer answers. Also: an agent can ask for an opinion without waiting (0072), copying from the keyboard (0073), the live output of a command (0074) | Only the decisions are written. To redo: tour, interface, decisions, getting started, README, every picture |

None of them touches SECURITY.md, CONTRIBUTING.md, `docs/theme`, `book.toml`,
`docs.yml` or `assets/`. None corrects an error of facts.md, section 1.

**A trap**: today's words for the interface have a short life. "Tree", "All",
"For you", "view", "press `3`", "`y` allows" must not enter a new text.

## What can be written now, and what must wait

| Now: no screen, no key, stable across the four versions | After 0.30.0 |
| --- | --- |
| Security and trust, except its lines marked by version (facts, section 9) | First steps, from the moment volee opens |
| What volee is, who it is for and not for | Answering, launching, reading, merging, tidying |
| Install, what the script does, update, uninstall (after the trials of facts, section 10) | The keys |
| What it costs and how to turn it off | The demo, and every picture |
| Other AIs, and what does not work with them | The README's picture and keys |
| The words: agent, mission, lead, coordinator, worker | Configuration: with 0.28.0 |
| Rules: recipes; architecture; index of decisions by subject | The birds: with 0.29.0 |
