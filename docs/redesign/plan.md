# Plan of the new site

Ten minutes to read. It builds on [audit.md](audit.md), [facts.md](facts.md) and
[research.md](research.md). The look is chosen apart, among three directions;
nothing here depends on it.

**To confirm**

1. The pages and their order (section 1).
2. The missions of the demo (section 2).
3. The tool: **Zola, with Pagefind for the search**, instead of mdBook
   (section 4).

## 1. The pages

**Rules.** One page answers one question. It opens with what you will be able to
do, and ends with the next page. The same invented team everywhere, the demo
included. A new word is explained where it is first needed. No link to a design
decision inside a sentence; a line "How to check" at the end of a section.

**Which agent.** volee is a tool for coding agents. Say "your agent" or "your
agents"; name Claude Code only for a useful fact: a command, a setting, a file, a
version, an account. A page that needs it says once that Claude Code is the agent
supported today, and the home page says it beside the install command. No promise
about another one. What is true of one agent is written on page 20, and the others
link to it.

**Which code host.** The same rule. Say "your code host" and "a pull request" (in French, "votre
hébergeur de code"); name GitHub only for a useful fact: the address of volee, the command `gh`,
what goes to GitHub. The home page, First steps and the README say once what volee can merge today.
What is true of one host is written on page 21, and the others link to it.

**When.** *Now* means that no key and no screen is needed. The rest waits for the
version named, because its words would be wrong on the day it comes out.

### Start here

| # | Page | The question | At the end, the reader | Comes from | Languages | When |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | **Home** | What is this, and is it for me? | Can say what volee does, has seen it, and has three ways on: play, install, "is it safe?" | New; first lines of introduction.md | EN, FR | Text now; picture after 0.30.0 |
| 2 | **Play** (the demo) | What is it like? | Has answered, refused and merged, without installing | New (section 2) | EN, FR | After 0.30.0 |
| 3 | **What volee is** | What does it do, and not do? | Knows if they are the right person for it | introduction.md; facts 5, 8 | EN | [Written](../src/content/docs/start/what-volee-is.md), for 0.30.0 |
| 4 | **How it works** | What is the idea behind it? | Has five words and one drawing in mind: agent, daemon, decision, mission, lead | concepts.md, overview.md | EN | [Written](../src/content/docs/start/how-it-works.md), for 0.30.0 |
| 5 | **First steps** | How do I start? | Has installed volee, played `volee demo`, connected their agent and answered one question | getting-started.md, installation.md, tour.md | EN, FR | [Written](home-texts/first-steps.en.md), for 0.30.0 |
| 6 | **Is it safe?** | What does it do to my machine? | Knows what it reads, writes and sends, what needs a yes, what it cannot prevent, what it costs, how to remove it | facts.md; SECURITY.md | EN, FR | [Written](../src/content/docs/start/security.md), for 0.30.0 |

"Is it safe?" is linked from the home page, the install step and the foot of
every page.

### Every day

Tasks, in the order one meets them. All in English, all after 0.30.0.

| # | Page | The question | At the end, the reader | Comes from |
| --- | --- | --- | --- | --- |
| 7 | **Answer an agent** ([written](../src/content/docs/guides/answer-an-agent.md)) | It asks me something: what now? | Answers a permission and a question, and knows what silence does | decisions.md; facts 6 |
| 8 | **Give work to an agent** ([written](../src/content/docs/guides/give-work.md)) | How do I start one? | Launches a mission, reads the command first, writes to the agent later | interface.md, tour.md |
| 9 | **Read and merge its work** ([written](../src/content/docs/guides/read-and-merge.md)) | Is it good, and how do I take it? | Reads the summary, the risk and the changes, asks for a fix, merges | decisions.md |
| 10 | **Roles** ([written](../src/content/docs/guides/roles.md)) | Who does what, and do I need them? | Knows that one agent is enough, picks a worker, a coordinator or a lead, and what holds each one | concepts.md, interface.md; ADR 0030, 0050 |
| 11 | **Work with a lead** ([written](../src/content/docs/guides/work-with-a-lead.md)) | I have more than two agents | Lets one session hand out the work, and knows what it may do in their place | interface.md, concepts.md; facts 6 |
| 12 | **Tidy up** ([written](../src/content/docs/guides/tidy-up.md)) | What is left behind, and can I remove it? | Ends an agent, closes a mission, removes a worktree without losing work | interface.md |
| 13 | **Make it yours** ([written](../src/content/docs/guides/make-it-yours.md)) | Too loud, wrong colours? | Sets theme, sound and notifications; meets the birds | configuration.md, themes.md, birds.md (0.29.0) |
| 14 | **When something is wrong** ([written](../src/content/docs/guides/troubleshooting.md)) | It does not do what I expected | Finds the case by what they see; starts with `volee doctor` | troubleshooting.md |

### Look it up

English only.

| # | Page | Holds | Comes from | When |
| --- | --- | --- | --- | --- |
| 15 | **Keys** | Every key, one table per screen | interface.md | 0.30.0 |
| 16 | **Settings** | The ten most changed first, then all of them | configuration.md, environment.md | 0.28.0 |
| 17 | **Commands** | Those a person types; those agents run | cli.md | 0.28.0 |
| 18 | **Rules** | Three recipes, then the full list | rules.md | Now |
| 19 | **With tmux, Rex, tuios or herdr** | What each one adds; none is needed | multiplexers.md | 0.30.0: the screens change again |
| 20 | **Agents** | One part for each agent supported, all with the same headings: version, what volee writes in its settings, the sessions shown, permission modes, the background, the account. Claude Code is the first. Then what an AI that is not listed can do (ask you a question) | installation.md "Hooks"; getting-started.md; multiplexers.md; mcp.md | [Written](../src/content/docs/reference/agents.md), for 0.30.0 |
| 21 | **Code hosts** | Where can I merge from volee, and what do I do elsewhere? One part for each case, all with the same headings: read, merge, checks, tidy up. GitHub is the first | decisions.md; architecture/git.md; the code | [Written](../src/content/docs/reference/code-hosts.md), for 0.30.0 |
| 22 | **Update and go back** | Updating while agents work, going back to an older version | installation.md | Now |

### What still depends on Claude Code

If volee supports a second agent, page 20 gets one more part, and these places are read
again. The pages not written yet are judged by what they come from.

| Page | What is true of Claude Code only |
| --- | --- |
| 1 Home | The line beside the install command; its row in "What it works with"; the questions on what leaves the machine and on the quota; `auto`, as an example |
| 2 Play | "The review uses your Claude account" |
| 3 What volee is, 4 How it works | The sentence "supported today"; in 3, one row of "Is it for you?" and `auto`, as an example |
| 5 First steps | The version, the first screens and the file they write, the command that starts a session that asks, the quota |
| 6 Is it safe? | **The most, and on purpose**: what goes to Anthropic, the quota, the settings file, the record of a finished session, the copy started by mistake |
| 8 Give work to an agent | The command shown before the launch, the models, the question about trusting the folder |
| 9 Read and merge its work | The review: the program that runs it, its model, its quota |
| 10 Roles | The names of the three editing tools, in the proofs; the file `CLAUDE.md` |
| 12 Tidy up | How a session in the background is ended |
| 13 Make it yours | The model, the effort and the permission mode of one agent, and the restart they need |
| 14 When something is wrong | The version, the lines missing from the settings, a mode that asks nothing |
| 16 Settings, 17 Commands | The models by name; `--agent claude` |
| 19 With tmux, Rex, tuios or herdr | What runs in the background, with no pane: a link to page 20 |

Pages 7, 11, 15, 18, 21 and 22 should need nothing but a link to page 20. How volee reads
Claude Code stays in the architecture pages.

### At the foot of the page, not in the menu

How volee is built (overview, daemon, Claude Code, git), the design decisions,
the roadmap, contributing, the changelog, the API. They keep their text, with the
corrections of facts.md. The decisions get an index by subject.

**Addresses.** Every address of today keeps answering: a page that stays
redirects to its new form, one that is gone redirects to the page that replaces
it (`guide/interface.html` to *Every day*, `guide/tour.html` to *Play*,
`guide/concepts.html` to *How it works*).

**French.** The button appears only on pages 1, 2, 5 and 6. Elsewhere a French
reader arrives on an English page, so each link out of a French page says "(en
anglais)". Pages 3 and 4 stay English: the French home therefore says the
essential of both by itself.

## 2. The demo: three missions, then four

**Added on 28 December 2026**: a first mission, "Talk to an agent". Its words and its scenes are in
[demo-words.md](home-texts/demo-words.md). The table below holds the three others.

The invented team of `volee demo`, drawn as birds: a lead, a mission and its
workers. A banner says all along: "This is a simulation. Nothing runs, nothing
is sent." Each mission has at most four actions, in any order one likes, and stands alone.

| | 1. An agent has a question | 2. Say no | 3. Take the work |
| --- | --- | --- | --- |
| **The scene** | One bird turns red and calls. Its agent hesitates between two ways to store dates. | An agent wants to run `git push --force origin main`. | A bird stands proud beside an egg: its work is finished. |
| **What you do** | 1. Open the request. 2. Read what each answer does. 3. Answer. | 1. Open the request. 2. Read the whole command and what it does. 3. Refuse, and write why. | 1. Open the work. 2. Read the risk and the one remark of the AI review. 3. Ask for a fix. 4. Merge. |
| **What you see** | It goes back to weaving, with your answer. | It reads your reason and takes another way: a branch and a pull request. | The fix comes, the egg opens. |
| **What you learn** | What agents want from you is gathered in one place. | A no is an answer, and a reason helps. Nothing is decided without you. | The review is an opinion; you decide; you merge what you read. |
| **What volee really does** | It holds the question for a day while the agent shows its own dialog too. The first answer wins. With no answer, nothing is decided. | It says in words what a command does when it is certain, and says nothing when it is not. The reason goes back to the model. The agent chooses what it does next: another way is likely, not certain. | It reads git and the transcript, sends your request to the agent, and merges only the commit you read: if the branch moved, it refuses. |
| **What the page adds** | | In a mode where the agent grants permissions by itself, volee shows none. Refusing is not a sandbox. | The review uses your Claude account. |

Then **free exploration**: the same team, more requests, the film of the birds;
and one line, "The real one: `volee demo`".

Always there: "show me", start again, leave. Every key has a button, and
sentences replace the drawing for a screen reader. In every case the wrong
choice (allowing the forced push) is possible, harmless, and explained.

**How it is made.** A small program in plain JavaScript, written for the page,
with no library: under 100 kB, loaded only when one starts to play. The other
way, compiling volee's whole interface for the browser, would never drift from
the real one. But that code also starts programs and reads git, so it would have
to be taken apart first, and a drawn terminal says nothing to a screen reader.

**What it shares with volee.** The price of our way is drift, so everything that
is data is not copied: it is **exported from the Rust code to files in the
repository, and a test compares them**. Whoever changes a word, a colour or a
feather sees the test fail, runs one command that writes the files again, and the
site follows. Read in the code of 0.29.0 and 0.30.0, not tried:

| What | Where it is today | Shared? |
| --- | --- | --- |
| The birds | `birds/`, three plumages, drawn by calculation. The folder uses nothing else of volee, and already draws a sheet of every state at every size (`birds::demo::sheet`) | Yes: the sheets, as pixels, with the place of each drawing |
| The invented team, its question, its permission, its finished work, its messages | `demo/scene.rs` and `demo/work.rs`, in the types the daemon sends, which already know how to become JSON | Yes, whole |
| What a command does, in words | `messages/effect.rs` | Yes: the sentence for each command of the demo |
| The themes | `theme/palettes.rs`, a table of eleven; the birds' own colours in `birds/paint.rs` | Yes |
| The words of the menu, the first gestures and their keys | `leader.rs` and `gestures.rs`, tables | Yes |
| The other keys | Conditions in the code (`app.rs`), and a help text beside | No: compared by hand. The demo uses few |
| The tree and the flights | `birds/scene.rs`, `painter.rs` | The tree as a still picture; the flights are redone, simpler |
| What happens after an answer, the explanations, the sentences for a screen reader, the French | Nowhere | No: written by hand. If a shared text has no French, the build of the site stops |

*On the Rust side*: one test in `volee-tui`, since most of this is private to
that crate, and the files it writes. No change to the program people install, and
no new dependency. CI already runs the tests, on macOS and Linux: the drawings
use a few powers and distances, so check first that both systems give the same
pixels.

*What it changes in the missions*: `volee demo` already has one question, one
permission and one finished work. The browser takes **that team** rather than
another one, so that a person who then types `volee demo` meets the same birds.
One thing is missing there: its permission is `make migrate`, too mild for "Say
no". Add the forced push to `volee demo`, or keep it for the browser alone.

*A single source read on both sides* is possible for the birds only: their folder
could be compiled alone for the browser (WebAssembly), flights included. It asks
for a crate of its own, one more tool to build the site, and a weight nobody has
measured. To look at again if redoing the flights by hand turns out poor.

*When*: once 0.29.0 and 0.30.0 are together on `main`. Both change the birds, and
the first gives them a new tree.

## 3. The README

[Written](../../README.md), for 0.30.0. It waits for the picture, and for the site its links lead to:
both go online together.

About as long as today (600 to 900 words), but with one still picture instead of
seven moving ones, and what volee does to the machine instead of the tour. In
this order:

| Part | Words | Says |
| --- | --- | --- |
| Logo, one sentence, at most four badges | 30 | A control tower for your coding agents, in your terminal |
| One still picture, light and dark | 20 | The real screen, on the invented team (0.30.0) |
| Why | 100 | Several agents, one attention: what waits for you, in one place |
| Try it | 90 | The link to the demo; the install command and, beside it, the agent supported today, Claude Code; `volee demo`, and what one should see |
| What it does | 150 | See, decide, read and merge, hand out: one line each |
| What it does to your machine | 180 | What it writes, what it sends, what it never does and the exceptions, the command that removes it |
| What you need, and status | 90 | Claude Code 2.1.330, git, macOS or Linux; before 1.0 |
| Links, contributing, licence | 70 | The site, security, contributing |

No table of keys: it is what gets old first. The part about the machine can be
written now, the picture waits for 0.30.0.

## 4. The tool

### Is mdBook enough?

For a book in one language, yes. For this site, no, for two reasons its own
documentation confirms:

- **One book has one language** (`book.language`). The request for several is
  [open](https://github.com/rust-lang/mdBook/issues/5). Pages in French would
  mean a second book, with its own menu, search and theme, and a button made by
  hand between the two.
- **One template for all pages.** A home page and a demo of their own mean
  fighting it, or building them beside it with something else.

What was thought to be against it is not: decisions can be left out of its search
(`output.html.search.chapter`), redirects exist, and its weight comes mostly from
one diagram library that we added.

### The candidates, tried

A throwaway trial on 28 December 2026, outside the repository: today's pages
built with mdBook 0.5.4, Zola 0.23.6 and Astro Starlight 0.43.4, under `/volee/`.
VitePress was set aside on paper: an application of 173 packages, whose next
major version is still an alpha. Sizes are for one page of text, compressed.

| Need | mdBook | Zola + Pagefind | Starlight |
| --- | --- | --- | --- |
| Weight of a page | About 100 kB without the diagram library (870 with it) | **What we write**: no script or style of its own | About 34 kB, menu and theme included |
| Two languages, on some pages only | No | **Yes**: `security.md`, `security.fr.md`; a page with no French has no French address | Yes, but it also publishes every other page under `/fr/`, in English with a notice (88 pages in the trial) |
| Search per language, without the decisions | One index | **Yes, both seen in the trial**: one index per language; a page is in only if marked | Yes (it uses Pagefind too); a page is left out with one line |
| A home page and a demo of our own | Against the grain | **Yes**: one template each | Yes, with components |
| Redirects | Yes | Yes: `guide/tour.html` leads to its new address, anchor kept | In the configuration of Astro (not tried) |
| What must be trusted to build | mdBook, one plug-in | **Two programs**, pinned by checksum | 280 npm packages installed; `npm audit` listed 7 known faults that day, in tools of the build |
| What comes ready | Menu, search, themes, small screens | **Nothing**: all of it is ours to write | Everything, already tested by many sites |
| Moving our pages | Nothing | 572 links between pages to rewrite, by a script | A header on each page; links to rewrite |
| Upkeep | Little | Little once written; before 1.0; its own changelog calls 0.23 "probably the most breaking version" | Regular: npm updates, versions before 1.0 |

### Recommendation: Zola, with Pagefind

The site has two unusual needs, a strong look and two languages on four pages,
and one constraint: a single person looks after it. Zola lets us write exactly
the page we want, and asks nobody to follow hundreds of packages. For a tool
whose security page asks for trust, a short list of what builds the site is also
an argument one can check.

**What it costs.**

- Writing what the others give: menu, small screens, light and dark, the search
  box, coloured code, the language button. About eight templates, one style
  sheet, one small script, then tested with the keyboard and a screen reader.
  This is the real price, and mistakes of accessibility would be ours.
- Moving about 90 pages: links, notes and the one page that includes
  CONTRIBUTING.md. A script does most of it, and a link checker proves it.
- Drawing the architecture diagram as a picture, which also removes 770 kB of
  script from every page.
- Pinning both programs, and reading Zola's changelog before moving to a new
  version. Nothing forces an update: an old version keeps building.
- Changing `docs.yml` in the same request that switches the site. Until then the
  present site stays online untouched.

**What would change our mind.**

- The whole site must exist in French, or in more languages: **Starlight**.
- Nobody wants to own a menu and a search box: **Starlight** too, and accept npm.
- French and the drawn home page are given up: **mdBook**, repaired: the least
  work of all.
- A first page made with Zola, home page and "Is it safe?" in both languages,
  misses the checklist of the research note: stop there, nothing else was moved.

## 5. In which order

1. **Now**: texts of pages 3, 4, 5 (first half) and 6. In parallel, the look.
2. **Once the look is chosen**: home and "Is it safe?" in both languages with
   Zola, on a branch, measured against the checklist. Then the other pages that
   can be written now, and the ones that only move.
3. **Once 0.30.0 is out**: pages 7 to 17, the rest of First steps, the demo, the
   README's picture. Each task page is tried on that version while it is written.
4. **Before switching**: links and old addresses checked, the trials of facts.md
   section 10 done, the demo tried by people who never saw volee.

Correcting SECURITY.md, the README and the introduction does not need any of
this: see [security-md-fixes.md](security-md-fixes.md).
