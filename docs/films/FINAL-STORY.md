# The final story film: its brief

What to do to replace the story film by one made with real agents. Read [README.md](README.md) whole first.

## Why

The film of the README, the first steps and the home page is a take with a **played** agent. It shows:

- a session that ends when its work is finished: the line `1 to resume` is there, and once the remark is sent
  the review window says that the work *left this list*;
- a card that names a model, when no model ran;
- neither the explanation of the change nor the AI review: they are a model's words.

## The scene

- The same band, the same look and the same seven steps, with **real agents**.
- It starts from one sentence said to a **lead** (an agent that talks with you and follows everything), which
  opens the mission.
- Other missions are in the tree, so that it is not empty.
- In the review: the explanation with its drawings (`a`), then the AI review (`r`).
- Steps 5 and 6, the reading and the remark, stay longer. The remark is typed slowly enough to be read.
- If the whole passes 75 to 90 seconds, make a second film, "Understand a change before you merge it", with the
  explanation and the AI review.
- Nothing is invented. Every key is the one the screen offers at that moment: play the scene with `--words` first.
- The words *the agent is played* leave the band (`played` in `BANDS`), and the captions.

## The tools

The program is the published binary of the version shown, never a build. The agents run on the test account the
journeys use (see [journeys/README.md](../../journeys/README.md)), never on a person's own account.

```sh
node docs/films/story.mjs film --volee <binary> --take <folder>
node docs/films/story.mjs draw --take <folder> --out <folder> --language en          # gif, mp4, sheet; then fr
node docs/films/story.mjs draw --take <folder> --out docs/public/films --language en --site   # then fr
```

`banded.mjs` makes the take and the film, `story.mjs` holds the scene and the band, `story.py` the played world.
For real agents, take `sandbox.py`, as the scenes with `agents` do: its home is the one of the trial.

The traps:
- 120 columns by 35 rows. Under 120 the review window loses its wide layout; over it the letters are too small.
- The trial has a home, a daemon and a hook port of its own, in a folder of its own. Stop only what it started.
- A new home is asked two things once (good practice, the language of the AI): answer them by command before the film.
- A card says that an action has not arrived until its agent runs `volee done`.
- If a session leaves while the window that sends the remarks is open, nothing is sent.
- volee drops a key that comes too soon after a window opens: wait for its words.
- What a model writes is not the same twice: wait for the words of volee, not for theirs.
- The guard refuses a screen with something private. Change the trial, never the guard, and never edit a take.
- French words in `docs/films` must pass `typos`.
- The entries of `films.json` are written by hand.

With a real agent there is no early leave: its session is still there when the review opens, and the remark reaches
it at rest. Take out the steps `leaves` and `resumed`, and the cut of the empty conversation (`leftOut`).

## The files to replace

- `assets/readme/story/story.en.gif`: English band, under 6 MB.
- `docs/public/films/story-en` and `story-fr`, each `.webm`, `.mp4` and `.webp`: under 1024 kB for a film and 150 kB
  for a still. Their entries in `films.json`, without the note that says the agent is played.
- The copy in the repository of the organization's profile: English band.
- `guides/ai-review`, in English and in French: the comment `<!-- film: ... -->` becomes the film of the review part.
- If a step changes: the text alternatives, the captions and the numbered lists of `README.md`, of
  `start/first-steps` in both languages, and of the home page (`docs/src/front/texts`).

The English band is for the README, the page of the organization and the English pages. The French one is only for `/fr/`.

## The same day

`conflict`, `conflict-solved` and `first-start` still show 0.30.0, and need the test account too (action 35 of the
mission that made this page). Make each one alone, with `make.mjs`.

## The checks

- From `docs/`: `npm run build`, `npm run check`, and the browser tests `films`, `weight`, `look` and `pages`.
- From the root: `typos`.
- Look at the sheet with the last picture of each step, in both languages.
- Play the film to its end on GitHub, in the light and in the dark theme.
- Look at the built pages at 1280 and 390 points wide.
