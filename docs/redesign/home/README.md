# The home page and the first page of the documentation

A proposal, not the published site. Open `index.html` in a browser: nothing is built,
nothing is loaded from elsewhere.

| File | What it is |
| --- | --- |
| `home.src.html`, `first.src.html`, `parts/`, `words.*.json` | the templates and the few words of the frame |
| `build.mjs` | puts the texts of `../home-texts` into them: `node build.mjs` |
| `index.html`, `first-steps.html`, `*.fr.js` | written by `build.mjs`, never by hand |
| `demo/` | the screen of volee: `words.js` (every word), `grid.js` (the cells), `tree.js` (the tree, alone), `engine.js` (what the keys do), `screen.js` (the drawing), `demo.js` (keyboard, mouse, size), `guide.js` (the three missions) |
| `decor.js` | the sky, the oak and the small birds behind the screen |
| `pieces.js`, `branches.js`, `oak.js` | the pieces of the screen in the text, the drawing of the branches, the oak of the screen saver |
| `fidelity.md` | what in the demo is not the real program |

The fonts and the birds come from `../styles`, with their licences in
`../styles/LICENSES.md`. `fonts/jetbrains-mono-signs.woff2` is a subset of JetBrains
Mono (SIL Open Font License 1.1): the signs the screen draws.
