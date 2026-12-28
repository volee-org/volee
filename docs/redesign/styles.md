# Three style directions

Drawn as real pages, in [`styles/`](styles/README.md): the top of the home page, a drawn
terminal and a piece of documentation, light and dark, English and French, from 320 to
2560 pixels wide. **No direction is chosen yet.** The words are nearly the same in all
three, so that the style is what gets compared.

| | A. The oak | B. The field guide | C. The control tower |
| --- | --- | --- | --- |
| Idea | The team, alive in its tree | A plate that teaches to read each bird | The page is built like volee: frames, a bar, keys |
| Mark | The crested bird on its branch | A swallow in flight, its wings draw the v | Two wings and a cursor, the first letter |
| Titles, text | Pixelify Sans, Figtree | Jersey 15, Alegreya Sans | Departure Mono, IBM Plex Sans |
| Best at | Being remembered | Teaching | Showing the tool |
| Weak at | Text pages must be much quieter; the real screen comes second | Shows one card of volee, not the whole screen | Birds are nearly absent; close to the sites of other terminal tools |

## Recommendation

B for the site and the mark; the oak of A for the page of the demo, where seeing the whole
team move has a use.

## Checked

- Text contrast is 4.5:1 or more, frames and focus ring 3:1 or more, in both themes
  (calculated on the rendered pages, canvas included).
- Everything is reached and used with the keyboard; the pause button and reduced motion
  stop all movement; no sideways scroll at 320 pixels.
- A window of 1800 or 2240 pixels and more, if it is tall enough, makes everything larger
  (1.25 and 1.5 times). The content stays in the middle, and the
  tree is drawn again larger, on whole pixels.

## Still open

- Nobody outside the project has seen the pages: whether a developer understands volee in
  five seconds is still to be tried.
- The terminal is a drawing. It is redone from the real screen after 0.30.0.
- The licence text of each font kept must ship with the site
  ([`styles/LICENSES.md`](styles/LICENSES.md)).
- The social card is not drawn.
