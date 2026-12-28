# The home page and the first page of the documentation

A proposal, not the published site. Open `index.html` in a browser: nothing is built,
nothing is loaded from elsewhere.

| File | What it is |
| --- | --- |
| `home.src.html`, `first.src.html`, `parts/`, `words.*.json` | the templates and the few words of the frame |
| `build.mjs` | puts the texts of `../home-texts` into them: `node build.mjs` |
| `stills.mjs` | the six steps of the demo as pictures of the screen, which `build.mjs` writes in the page: for a phone, for reduced motion, and without JavaScript |
| `index.html`, `first-steps.html`, `*.fr.js` | written by `build.mjs`, never by hand |
| `demo/` | the screen of volee: `words.js` (every word), `grid.js` (the cells), `tree.js` (the tree, alone), `engine.js` (what the keys do), `screen.js` (the drawing), `score.js` (the six steps that the scroll plays, each gesture a computed state), `demo.js` (keyboard, mouse, size), `guide.js` (the four missions), `talk.js` (the field and the requests to write to an agent) |
| `play.js` | the scroll: which state for which place of the page, how the screen catches up with it, and who has the keyboard |
| `wheel.js` | a mouse wheel with notches, made smooth; the trackpad, the keyboard, the bar and the links stay with the browser |
| `oak.js`, `oak.png` | the opening: the oak of the screen saver, whose birds do what the agents of the demo do; its picture, for a page without JavaScript |
| `pieces.js`, `branches.js` | the pieces of the screen in the text, the drawing of the branches and the locks beside the guards |
| `walk.js`, `scenes.js` | what moves in the rest of the page: one movement for a section, worked out from the place of the page; the three skies and their birds |
| `shade.mjs`, `demo/shades.js` | the colours of the diffs, taken once from `delta`: run it after a change of a diff in `demo/words.js` |
| `roles.js` | who does what: the birds and the lines around the names, which are words of the page |
| `fidelity.md` | what in the demo is not the real program |

The fonts and the birds come from `../styles`, with their licences in
`../styles/LICENSES.md`. `fonts/jetbrains-mono-signs.woff2` is a subset of JetBrains
Mono (SIL Open Font License 1.1): the signs the screen draws.
