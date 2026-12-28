# Three style directions

Drawn as real pages (1440x900 and 390x844, night and day, English and French)
and shown to the maintainer on a private page. **No direction is chosen yet.**
This note keeps what is needed to build the chosen one. All three carry the
same words, so that only the style is compared.

| | The tree | The field guide | The terminal |
| --- | --- | --- | --- |
| Idea | The birds screen is the first screen of the page | A plate where each bird shows one state, with its name | The page is built like the tool: frames, a list, a request, a line of keys |
| Leads with | Night | Day | Night |
| Titles | Pixelify Sans | Jersey 20 | Departure Mono |
| Text | Atkinson Hyperlegible | Figtree | IBM Plex Sans |
| Ground, night | `#11121f` | `#2a2147` | `#1e1e2e` |
| Ground, day | `#9fd0f2` | `#ffd34d` | `#ffffff` |
| Accent, night / day | `#fff0cf` / `#17162e` | `#ffd34d` / `#1d1830` | `#cba6f7` / `#6a3fc0` |
| Mark | A swift seen from below | A round bird, facing you | A bird above a prompt |
| Lowest text contrast, night / day | 11.8 / 9.0 | 9.2 / 8.0 | 8.1 / 6.8 (5.7 in the drawn screen) |
| Best at | Being recognised | Teaching | Showing the tool |
| Weak at | Calm: text pages must be much quieter | Looking like a terminal tool | Standing apart: Zellij also frames its page |

Contrasts are calculated on the text pairs of the mock-ups, not measured on a
finished site.

## Recommendation

The tree for the home page and the swift for the mark, with the plate of the
field guide right below it and in the teaching pages. If the tree is too much
for a tool that touches code: the terminal, with the birds kept for the demo.
A style and a mark can be chosen apart.

## What is provisional

- The birds and the night scene come from the 0.29.0 drawings; the day scene is
  a recolouring made for the mock-ups, not something volee draws.
- The terminal screen is drawn by hand from the `volee demo` text. It is redone
  after 0.30.0.
- Nobody outside the project has seen the pages: whether a developer
  understands volee in five seconds is still to be tried with real people.
- The marks are 16x16 drawings. The final files (favicon, 180 px, social card)
  are not made.
