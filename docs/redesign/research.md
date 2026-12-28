# Research for the new site, logo, README and demo

Written on 28 December 2026, before anything is drawn. It says what to keep,
what to leave out and why, and ends with the checklist the three style
directions, then the site and the demo, are judged by.

How to read the claims:

- **[S]** a source says it, and the page was opened for this note.
- **[M]** measured or seen here: one cold load per page in a headless Chrome,
  at 1440 x 900 and sometimes 390 x 844, on a fast connection. Weights are
  solid. Layout shifts are indicative. Load times are not quoted.
- **[J]** our judgement. Nobody proved it.

## The short version

1. **First screen: one sentence, one real picture of the product, one command,
   one second way in.** For us that second way is the demo.
2. **Pixels are for the logo, titles, birds and frames. Text to read is set in
   a normal typeface.**
3. **The light theme has to be designed.** Of our eight accents on light, six
   are too pale for text and four even for icons.
4. **Safety is shown, not claimed:** what volee writes, what it never does, what
   it cannot stop, how to remove it, one click from the home page.
5. **Everything that moves can be paused, and stops when the system asks for
   less motion.** Our GIFs cannot do that.

## 1. Home pages and documentation of terminal tools

Opened and looked at: [Ghostty](https://ghostty.org/),
[Zellij](https://zellij.dev/), [Helix](https://helix-editor.com/),
[Atuin](https://atuin.sh/), [mise](https://mise.jdx.dev/),
[Bun](https://bun.com/), [uv](https://docs.astral.sh/uv/),
[fish](https://fishshell.com/), [Starship](https://starship.rs/),
[Charm](https://charm.land/), [OpenCode](https://opencode.ai/),
[Conductor](https://www.conductor.build/), [Herdr](https://herdr.dev/),
[Warp](https://www.warp.dev/).

**What the clearest first screens share [M].** A short title, one or two
sentences that say what the tool does, then the product itself. Zellij, Atuin, Bun and mise put the install command and the
product side by side, so that a visitor sees it and can try it without
scrolling. Ghostty has only its ghost, one sentence and two buttons: that works
for a name people already know, which ours is not [J].

Attention falls fast: in an eye-tracking study, people spent 57% of their viewing time above the fold and 74% in the first two
screens ([NN/g](https://www.nngroup.com/articles/scrolling-and-attention/)) [S].

**Three to learn from.**

- *Atuin*: a retro window drawn around a real-looking session, a mascot that
  sits on the frame, large plain type, and a line of three facts ("Open source,
  Local-first, End-to-end encrypted sync"). Warm, and readable at once.
- *Zellij*: the page is laid out like the tool, with titled frames and a key bar
  at the bottom. The demo has a visible pause control, and its 20 running
  animations drop to 0 when reduced motion is on [M].
- *Conductor*, the nearest subject to ours: "Run a team of coding agents on your
  Mac." A pixel wordmark, then everything else in plain type.

**Pixel and retro sites that stay readable.** Opened:
[Departure Mono](https://departuremono.com/),
[Geist Pixel](https://vercel.com/font?type=pixel),
[PICO-8](https://www.lexaloffle.com/pico-8.php), [TIC-80](https://tic80.com/),
[Aseprite](https://www.aseprite.org/), [GB Studio](https://www.gbstudio.dev/),
[Poolsuite](https://poolsuite.net/).

- Aseprite and GB Studio sell pixel tools with pixel art in the picture and a
  normal sans-serif for the text. They are the easiest to read [J].
- TIC-80 sets whole paragraphs in a pixel font, in white on dark blue. It has
  charm for two lines and is tiring after that [J].
- Departure Mono shows its font at 11, 22, 55 and 121 px [M]: whole multiples of
  its grid, which keeps the pixels square and sharp.
- Poolsuite imitates a whole old desktop: a lovely toy, a poor place to look
  something up [J], and 8.9 MB [M].

**Keep:** the sentence, the product, the command and the demo in the first
screen; frames and key hints borrowed from the terminal; one mascot family, the
birds. **Leave out:** a site that imitates an operating system, scan lines or
flicker over text, a carousel, and a hero with no picture of the product.

**To the first success [J].** The best path we have is `volee demo`, because it
needs no setup and touches nothing. The order should be: play in the browser,
install, `volee demo`, then real agents. Each step ends with "you should see
this", in words and in a picture.

## 2. Documentation that teaches

[Diátaxis](https://diataxis.fr/start-here/) separates four needs: learn
(tutorial), do (how-to), look up (reference), understand (explanation) [S].
Its advice on [tutorials](https://diataxis.fr/tutorials/) is directly useful:
show where the reader will arrive, give things to do rather than explanations,
and take responsibility for their success [S].

Two limits. Its author says to use it
[as a guide, not a plan](https://diataxis.fr/how-to-use-diataxis/) [S], so four
menus named after the four kinds would be a mistake. And
[Hillel Wayne](https://hillelwayne.com/post/problems-with-the-4doc-model/)
argues it lacks a *conceptual overview*, read before the tutorial by people
deciding whether to go further [S]. volee has a model to learn (lead, mission,
worker, decision), so it needs one.

**Keep [J]:** an order for a beginner: what volee is (one page, one drawing),
first steps, everyday tasks, is it safe, then reference and design decisions.
One need per page. A tutorial has one path, no options, and about ten minutes.
Each page opens with what you will be able to do. Examples use one invented team
everywhere, the same as the demo. **Leave out:** the decision records in the
main menu, where they bury the guide today.

## 3. The interactive demo

No study of a terminal demo in the browser was found. The nearest evidence is
about product tours, published by companies that sell them. It shows links, not
causes:

- Chosen beats imposed. Chameleon reports 64% completion when the person starts
  the tour, against 33.5% on average
  ([2024](https://www.chameleon.io/benchmark-report-24)); UserGuiding, 49.3%
  against 16.7% for tours that start alone
  ([2026](https://userguiding.com/our-data)) [S].
- Long loses. Chameleon sees a fall to 21.6% at five steps. UserGuiding finds no
  measurable difference between 2-3 and 4-6 steps, then 13.7% from seven [S].
- Screens to read before acting do not help: with 70 people, success was the
  same with or without the tutorial (91% and 94%), and tasks felt *harder* after
  it ([NN/g](https://www.nngroup.com/articles/mobile-tutorials/)) [S].

What good ones do, opened here [M]: [Tour of Go](https://go.dev/tour/welcome/1)
opens on a program that already runs. The
[Svelte tutorial](https://svelte.dev/tutorial/svelte/welcome-to-svelte) has a
"solve" button for whoever is stuck, and on a phone one switch between text and
editor. [Learn Git Branching](https://learngitbranching.js.org/) has levels,
`undo`, `reset` and a free sandbox
([its README](https://github.com/pcottle/learnGitBranching)), but its welcome
window runs off a phone screen.

**Keep [J]:** it starts on a click, never alone. Three missions of at most four
actions each, every one useful by itself. The first action comes within ten
seconds. One instruction at a time, next to the place to act. A wrong key is
harmless and says what to do. "Show me", restart and "explore freely" are always
there. The same key as in volee, and a button that says the key, so that a phone
and a mouse can do everything. The risky command is refused in the demo *and*
the page says what volee really does then. **Leave out:** an account, a timer, a
score, a typed shell on a phone, sound that starts alone.

## 4. Accessibility and speed: numbers we can check

Target: WCAG 2.2 AA. All rows were read at their source.

| What | Threshold | Source |
| --- | --- | --- |
| Text contrast | 4.5:1; 3:1 for large text (24 px, or 18.5 px bold). Not rounded. Logos are exempt | [1.4.3](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) |
| Icons, borders of controls, states | 3:1 | [1.4.11](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) |
| Focused element | Never fully hidden, by a sticky bar for example | [2.4.11](https://www.w3.org/WAI/WCAG22/Understanding/focus-not-obscured-minimum.html) |
| Focus ring | As large as a 2 px outline, 3:1 between states (AAA, we take it) | [2.4.13](https://www.w3.org/WAI/WCAG22/Understanding/focus-appearance.html) |
| Click targets | 24 x 24 px, or enough space around | [2.5.8](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html) |
| What moves alone, beside other content, for over 5 s | Pause, stop or hide | [2.2.2](https://www.w3.org/WAI/WCAG22/Understanding/pause-stop-hide.html) |
| Flashes | No more than 3 per second | [2.3.1](https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html) |
| Single-key shortcuts (`y`, `n`) | Can be turned off or remapped, or act only when the demo has the focus | [2.1.4](https://www.w3.org/WAI/WCAG22/Understanding/character-key-shortcuts.html) |
| Keyboard | One can always leave the demo with the keyboard | [2.1.2](https://www.w3.org/WAI/WCAG22/Understanding/no-keyboard-trap.html) |
| News ("the agent asks you") | Announced without moving the focus | [4.1.3](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html) |
| Narrow or zoomed | No sideways scrolling at 320 px | [1.4.10](https://www.w3.org/WAI/WCAG22/Understanding/reflow.html) |
| Loading, for 75% of visits | LCP 2.5 s, INP 200 ms, CLS 0.1 or less | [web.dev](https://web.dev/articles/vitals) |

Low contrast is the most common fault of the web: 83.9% of a million home pages
([WebAIM 2026](https://webaim.org/projects/million/)) [S].

**Our present colours [M].** On Mocha (dark), the eight accents are at 7:1 or
more; the muted grey `#6c7086` has 3.36 and fails for text. On Latte (light,
`#eff1f5`): lavender 2.81, green 2.96, peach 2.64 and yellow 2.31 fail even for
icons; teal 3.31 and blue 4.34, the link colour, fail for text; mauve 4.79 and
red 4.80 pass. So the light theme needs darker accents of
its own, and a state must never rest on colour alone.

**Our present site [M].** The home page weighs 1,575 kB, of which 844 kB is
script: the diagram library loads on every page, while one page draws with it.
Its content jumps while loading (CLS 0.49 at 1440 px, 0 on a phone). The tour
GIFs last from 11 to 39 s, loop, and cannot be paused or stopped by the
reduced-motion setting: a failure of 2.2.2. A short video with controls, or
frames drawn by the page, would pass.

**Pixel fonts.** No study of their legibility was found, so we stay careful
[J]: titles, labels and numbers only, 22 px or more, whole multiples of the
grid, never a paragraph. WCAG itself warns that its ratios may not suffice for
"thin or unusual" fonts; we ask 4.5:1 for pixel text at any size [J]. The French
pages need é, è, ç, œ and capitals with accents. Open Font License and Latin
Extended are declared in the
[Google Fonts repository](https://github.com/google/fonts/tree/main/ofl) for
Pixelify Sans, Silkscreen, Press Start 2P, VT323, Jersey 10 and Tiny5 [S].
Departure Mono is OFL too [S]; its French accents still have to be checked.

**Motion.** Most interface animations should last 100 to 400 ms
([NN/g](https://www.nngroup.com/articles/animation-duration/)) [S]. For the
birds: few frames, small area, stopped when out of sight [J].

**Budget [J]**, set against real pages (OpenCode 487 kB, Atuin 543, Bun 583,
Ghostty 588 [M]; median mobile home page about 2.6 MB in 2025,
[HTTP Archive](https://almanac.httparchive.org/en/2025/page-weight) [S]): home
page under 500 kB, script under 100 kB before the demo starts, two font files
served by us, every image with its size written.

## 5. What gives confidence

Opened: the security or install pages of
[Claude Code](https://code.claude.com/docs/en/security),
[mise](https://mise.jdx.dev/security.html),
[OpenCode](https://opencode.ai/docs/permissions/),
[Zed](https://zed.dev/docs/ai/privacy-and-security),
[uv](https://docs.astral.sh/uv/getting-started/installation/) and
[rustup](https://rust-lang.github.io/rustup/installation/index.html).

**Keep:**

- *mise's table: risk, what controls it, on or off by default* [M]. It admits
  "Off" where that is the truth, and says trusting a project means trusting its
  code. The best model for our page.
- *Claude Code's plain limit*: no system is immune to all attacks, and the
  person stays responsible for what they approve [S].
- *Removal next to installation*: uv gives the steps, data included; rustup says
  it in one line on the first install page [S].
- *Bun's two small links*: "View install script" under the command, "reproduce"
  under the benchmark [M].

**Our installer [M]** (0.26.0) holds a SHA-256 for each archive, checks it, and
runs only once the whole script has arrived. It can also change the `PATH`; an
environment variable prevents it. We may say exactly that. We may not call it
proof against a compromised release: the sums come from the same place as the
archives [J].

**Our own material is strong.** `SECURITY.md` already says that any process
running as you is trusted, and that volee stops an agent that oversteps, not a
program built to deceive. That frankness belongs on the site, in both languages.
But it also says volee "never deletes branches", while
[ADR 0035](../src/adr/0035-closing-deletes-proven-branches.md) lets it delete a
local branch it created, once proven merged. **One false promise on this page
spoils the others: each sentence must be checked against the code and the
decisions.**

**What sounds false [J]:** "secure", "safe" or "private" with no mechanism;
padlocks and shields; "trusted by" with a number and no source, seen on two of
the pages above; quotes from nobody in particular; safety told only by the
friendly mascot; "nothing leaves your machine" without the exceptions (Claude
Code, git and `gh` do talk to the network).

## 6. README and logo

**What the studies say.** In 393 repositories, READMEs commonly said *what* and
*how*, while many lacked the *purpose* and the *status*
([Prana et al.](https://arxiv.org/abs/1802.06997)) [S]. Over 1,950, popular
projects mostly had well organised READMEs with lists, images and links
([Venigalla and Chimalakonda](https://arxiv.org/abs/2206.10772)) [S]: a link,
not a cause.

**What others do [M].** Of eleven READMEs scanned, five switch an image between
light and dark (OpenCode, Atuin, Zellij, uv, Helix), as ours does. Length goes
from 195 words (Helix) to 3,839 (lazygit); uv and Zellij, the closest to our
need, have 737 to 1,080.

**Keep [J]:** logo, one sentence, one still image, the command, why it exists,
what it may touch and how to remove it, status (before 1.0, macOS and Linux),
then links to the site and the demo. 600 to 900 words. At most four badges, no
row of GIFs: they move together and the page says nothing until they load.

**Limits to respect.** Social image: 1280 x 640 px, under 1 MB
([GitHub](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/customizing-your-repositorys-social-media-preview)) [S].
Icons: a 32 px `.ico`, an SVG that can change with the dark theme, a 180 px PNG
for Apple
([Evil Martians, 2026](https://evilmartians.com/chronicles/how-to-favicon-in-2021-six-files-that-fit-most-needs)) [S].

**The logo [J].** The present mark is seven birds in a V: a good idea, since
*volée* is a flight of birds, but seven shapes become dots at 16 px and nothing
in it recalls the pixel birds of the product. A pixel mark should be drawn first
on a 16 x 16 grid and scaled by whole numbers, never shrunk from a large one. It
must work in one colour, on dark and on light, and be told apart by its outline.

## Checklist

**Style directions** (logo and top of the home page)

- [ ] In five seconds, a developer can say what volee is, for whom, and what to do next.
- [ ] The first screen, at 1440 x 900 and at 390 x 844, has the sentence, the product, the command and the demo.
- [ ] The logo is recognised at 16, 32 and 180 px, in one colour, on dark and light, with sharp pixels.
- [ ] Pixel type is used for titles and labels only, at 22 px or more; body text is 16 px or more in a normal face; French accents are right.
- [ ] Text is at 4.5:1, icons and control borders at 3:1, in **both** themes, by calculation.
- [ ] It looks like volee's birds and terminal, not like a game console or another tool of the list above.
- [ ] It still looks serious without any animation.

**Site**

- [ ] From the home page, "is it safe" and "remove it" are one click away, in English and in French.
- [ ] Every promise has a mechanism and a link to the code, a decision or a command that proves it; limits have the same weight.
- [ ] No invented opinion, number, user or logo.
- [ ] A beginner reaches `volee demo` from the home page with one command, and is told what they should see.
- [ ] Each page answers one need, and says at the top what the reader will be able to do.
- [ ] Home page under 500 kB; LCP under 2.5 s, INP under 200 ms, CLS under 0.1.
- [ ] Everything can be done with the keyboard, focus is always visible, nothing scrolls sideways at 320 px, the language of the page is declared.
- [ ] What moves for over 5 s has a pause, and nothing moves alone under reduced motion.

**Demo**

- [ ] It starts on a click; the first action comes within ten seconds; three missions, four actions each at most.
- [ ] "Show me", restart, free exploration and leaving are always reachable.
- [ ] Every key has a button; keys act only when the demo has the focus; `Tab` or `Esc` leaves it.
- [ ] With a screen reader, each request is announced and each mission can be finished.
- [ ] It says it is a simulation, and does nothing the real volee does not do.
- [ ] Someone who never saw volee finishes the first mission without help: tried with real people, not assumed.

## Not verified

- No legibility study of pixel fonts and no study of terminal demos in the browser was found; those rules are judgement.
- Tour figures come from vendors, who count completion each in their own way.
- Our page measures are single runs in a laboratory. The final site must be measured again, on a slow connection and a real phone.
- The accents of Departure Mono and of Geist Pixel, and the licence of the latter, before either is chosen.
