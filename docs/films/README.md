# The films of the guide

Short films of the real program, one thing in each. They have no sound and no sentence, so
that the same film serves the English and the French pages.

```sh
(cd docs && npm ci && npx playwright install chromium)
node docs/films/make.mjs --volee <binary>                       # all of them
node docs/films/make.mjs --volee <binary> answer-a-permission   # one
```

`--sheets <folder>` also makes a sheet for each film, one picture a second, to look at it at once.
`--words` makes no film: it plays the scene and prints the screen after each step, to write a scene.
It needs `tmux` and `ffmpeg` (with `libsvtav1` and `libx264`), and writes in
`docs/public/films`, or in the folder given with `--out`. Make them all again when the
interface changes.

| File | What it is |
| --- | --- |
| `<name>.webm` | AV1, the lightest. Its type is `video/webm; codecs="av01.0.05M.08"`: with it, a Safari that cannot read it takes the other one |
| `<name>.mp4` | H.264, which Safari reads |
| `<name>.webp` | A still picture of the same size, taken when the film says the most |
| `<name>.gif` | For the README, when the scene asks for it |
| `films.json` | The size and the length of each film, and the volee it shows |

## What is true in them

- **The program draws.** It runs in a terminal of its own, and each cell is copied with its
  character and its colors. No word is changed, and no picture is made again by hand.
- **The strip under the screen is not volee.** It shows the keys that are pressed.
- **A wait may be cut**, and it shows: the screen darkens for a moment. Nothing else is cut, and
  nothing goes faster than it did.
- **Nothing private is shown.** A film is refused when a screen has an e-mail address, a folder of
  a person, an organization, a token, or a name of the machine that films. The home folder is a
  new one, and the terminal has none of the variables of the person. One folder may be read: the one
  that the run has just made for its agents, by its exact name.
- **The agents are invented, or real.** Most films show `volee demo`. A scene with `agents` starts small
  real ones, on the test account of the [journeys](../../journeys/README.md) and with their harness.

## Write a scene

One file in `scenes/`, whose name is the name of the film. 60 columns at most, or a phone
cannot show it (a scene that is only a `picture` may be wider), and as few `rows` as the screen needs. The program is ready when the text of `start` is
on the screen. Then come the steps of `before`, which are not in the film, and those of `steps`,
which are. The last picture stays a second at least.

| Step | What it does |
| --- | --- |
| `{ key: "M" }` | Presses a key, with the name tmux gives it: `Enter`, `Escape`, `C-q` |
| `{ write: "text" }` | Types a text, letter by letter. It is not in the strip: the screen shows it |
| `{ hold: 1.2 }` | Waits, in seconds: the time to read |
| `{ key: "m", unless: "text" }` | The same, but not when the screen has this text already |
| `{ key: "Enter", only: "text" }` | Any step can have it: it is done only when the screen has this text, or one of them when a list is given |
| `{ see: "text" }` | Waits until the screen has this text, or one of a list. The film fails when it never comes |
| `{ cut: "text" }` | The same, and the wait is cut out |
| `{ ask: ["commits", …], out: true }` | Asks `sandbox.py`, and cuts that wait out |
| `{ still: true }` | The still picture is this one. Without it, the end |

A scene may have a `note`: what is not on the screen and matters to who writes the caption. It goes in `films.json`.

volee drops a key that comes too soon after a window opens: wait for what it shows, with `see`.

### With real agents

`agents` is what is prepared before volee opens, and `{ ask: [...] }` the same in a step: see `sandbox.py`.
It calls a model and lasts a minute or more. What the agents write is not the same twice: wait for the
words of volee, not for theirs.

The agents of a film read nothing of yours. Their home is the one of the trial, and the system refuses
to read your own: only this repository, Claude Code and the test token stay open. Each run tries to
list your home first, and stops when it can. So the program cannot be built there: give it with `--volee`.

`first-start` plays the first start as its page says it: an empty folder, `claude` typed there once, yes,
`/exit`, then `volee`. Since 0.34.0 the AI that looks for the projects works in an empty folder of volee's
own, which Claude Code does not trust yet: the film shows volee saying so, `t`, and the yes given inside
volee. That AI may then ask a yes for a command that lists the folders, or ask about a folder, or neither:
the steps with `only` press Enter each time it does, four times at most.

A new home is asked two things once since 0.34.0: what volee does by itself, and the language of the AI.
The home of a film with real agents has them answered already, as in the journeys, the takes of the birds
close them with Escape, and `first-start` shows the first as a step of the guided start.

## The birds

The pictures of `guides/birds` are in `docs/public/birds`, and have a command of their own:

```sh
node docs/films/birds.mjs --volee <binary>            # all of them
node docs/films/birds.mjs --volee <binary> waiting    # one
```

It also needs `cwebp` and `python3`. `takes.mjs` says what is taken, and how each bird gets there.

- **The screen is that of a real volee**, with a daemon, a git repository and commits. **The agents
  are invented**: `flock.py` sends the hooks that Claude Code would, with `journeys/fakeclaude.py`. No
  model is called and no account is read. So one bird goes through all its states, on the same branch.
- The roles, and the bird with an envelope, are those of `volee demo`.
- One point that volee draws is one pixel of the file, without any loss: the file is read back and
  compared. The site enlarges it by a whole number.
- `<name>-frames.webp` has all the pictures of a movement side by side, ten a second, as volee draws
  them. A state goes round from one picture to the same one, a moment later.
- No picture has a letter in it: a name or a bubble would not be read at that size, and the command
  refuses it. In the tree, the invented agents are called `_`, and volee writes no such name.

## When the interface changes

With the binary of the new version, on a machine that has nothing heavy to do:

```sh
node docs/films/all.mjs --volee <binary>
```

That is every film, every bird, and the picture of the tree in the README, each made alone: one that fails
stops no other. At the end it says what failed, and exits with 1 when anything did. `--dry` only says what it
would do, a name or more makes only those, `--out <folder>` puts everything in a folder of its own, to try
without touching the site, and `--sheets <folder>` puts the sheets where you say.

It needs the binary, tmux, ffmpeg, the Chromium of Playwright (`cd docs && npm ci && npx playwright install chromium`)
and, for the five films with real agents (`conflict`, `conflict-solved`, `deliver`, `first-start`, `talk`),
the test account of the journeys: they call a model, and are tried twice. Count twenty to forty minutes.

It ran whole once, for 0.34.0, in about thirty minutes: 24 of 28 made. The tree of the README failed on a check
of the old tree, corrected since. Three films with real agents failed: the test account had reached its weekly
limit, which Claude Code says on the screen and answers as an error 429. Such a film is not forced: it is made
again alone, with `make.mjs`, once the limit is reset, and `films.json` says meanwhile which volee it shows.

- [ ] **A scene that fails** waits for words the screen no longer has. `--words <name>` prints what it shows
      now. The scenes that read or merge `docs-fix` open To review (`R`) first, before the film starts.
- [ ] **Look at each sheet**, then read again the text for those who cannot see the film, and its caption,
      in English and in French: `git grep -n "public/films/" docs/src/content README.md`.
- [ ] **The README.** Its tree is made by the command above. Its film is `assets/readme/story/story.en.gif`, made by `story.mjs` (below); the site's copies are `story-en` and `story-fr`, made with `--site`. Its birds are `node assets/readme/gifs.mjs`. Its oak comes from
      the site: build it, then `node assets/readme/build.mjs`.
- [ ] **The marked passages.** `git grep -n "with the next release" docs/src/content SECURITY.md`: `remove` goes
      away with the defect it describes, or with the advice the mark names when its condition came true, `re-read` is tried again on the new version. No mark is left after. A mark
      often quotes the new words of the screen: check them on the screen, not on the mark. `SECURITY.md` is read
      again whole, and the home page too (`docs/src/front/texts`), which has no mark.
      Today: none is left, in either language, nor in `SECURITY.md`.
- [ ] **When the tree changes**, every film that shows it is made again, with its text and its caption. The tree is
      the subject of `tree` (`start/what-volee-is`, `guides/roles`), `look-around` and `launch` (`start/first-steps`,
      `guides/give-work`), `mission-start`, `mission-actions` and `deliver` (`guides/run-a-mission`), and `talk`
      (`guides/give-work`). It is at the start or the end of `answer-a-permission` and its GIF in the README, `close`,
      `worktrees`, `journal`, `settings`, `theme`, `to-review`, `history`, `launched` and `lead-tabs`. `fix`, `merge`,
      `review`, `explain`, `conflict` and `conflict-solved` start in To review. `first-start` is made again when the screen of the AI changes its words.
- [ ] **A new state of the birds.** When one appears, as the bird that sits awake did in 0.34.0, it needs a take in `takes.mjs`, its
      picture and its card in `guides/birds`, and its row in `reference/signs`, in both languages. A state
      that means something new has its card and its row read again too.
- [ ] **The version and its date**: a new part at the top of `project/whats-new`, in both languages. `films.json`
      says which volee each film shows.

## The story film of the README

`story.mjs` makes one film of one work, from its launch to its merge, for the README. It is apart from the scenes
above: its agent is played by `story.py` (a stand-in `claude` and the hooks a real session sends, with the helpers
of the journeys), so no model is called, and the project it works in is invented. volee is the real program, with
a home, a daemon and a hook port of its own.

```sh
node docs/films/story.mjs film --volee <binary> --take <folder>
node docs/films/story.mjs draw --take <folder> --out assets/readme/story --language en
node docs/films/story.mjs draw --take <folder> --out assets/readme/story --language fr
```

`film` keeps every screen with its time (the take). `draw` makes the film from a take: the screens as volee drew
them, and above them a band, not part of volee, that says the step, its keys and one sentence. One take gives the
film in each language. The terminal is 120 columns wide, the least at which the review window shows its files
beside the change. Two things differ from a real agent, and the film says that the agent is played: its
conversation is empty, so the film leaves it at once; and its session ends when its work is finished, so volee
hands the remark over by resuming it. The explanation of a change and the AI review are a model's words: they are
not in this film.

[FINAL-STORY.md](FINAL-STORY.md) is the brief of the film that will replace it, with real agents.

`banded.mjs` holds what the films with a band share: the take, the cuts, the band and the files.

## The film of a change

`diff.mjs` makes the film of guides/read-and-merge, "Read a change and comment the code": the same band, the same
played agent (`diff.py` adds its project and its change to `story.py`), from the key that opens a change to the one
that sends the remarks. What comes before, the launch and the work, is played and not filmed.

```sh
node docs/films/diff.mjs film --volee <binary> --take <folder>
node docs/films/diff.mjs draw --take <folder> --out docs/public/films --language en --site
node docs/films/diff.mjs draw --take <folder> --out docs/public/films --language fr --site
node docs/films/stills/diff.mjs --take <folder>
```

Without `--site`, `draw` also makes the sheet with the last picture of each step. The last command makes the two
screens with numbered marks of the same page, in `docs/public/review`, from the same take. The entries of
`films.json` are written by hand, with what `draw` prints. Old and new side by side (`u`) is not in the film: it
needs 160 columns in 0.34.0, and the film has 120.
