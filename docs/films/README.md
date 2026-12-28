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
  new one, and the terminal has none of the variables of the person.

## Write a scene

One file in `scenes/`, whose name is the name of the film. 60 columns at most, or a phone
cannot show it, and as few `rows` as the screen needs. The program is ready when the text of `start` is
on the screen. Then come the steps of `before`, which are not in the film, and those of `steps`,
which are. The last picture stays a second at least.

| Step | What it does |
| --- | --- |
| `{ key: "M" }` | Presses a key, with the name tmux gives it: `Enter`, `Escape`, `C-q` |
| `{ write: "text" }` | Types a text, letter by letter. It is not in the strip: the screen shows it |
| `{ hold: 1.2 }` | Waits, in seconds: the time to read |
| `{ see: "text" }` | Waits until the screen has this text. The film fails when it never comes |
| `{ cut: "text" }` | The same, and the wait is cut out |
| `{ still: true }` | The still picture is this one. Without it, the end |

volee drops a key that comes too soon after a window opens: wait for what it shows, with `see`.
