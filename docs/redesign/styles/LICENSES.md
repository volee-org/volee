# Fonts of the three directions

Each file is served with the page; nothing is loaded from another site. The files
are the Latin subsets that Google Fonts serves, not modified by us, except
Departure Mono, taken from its own site. French accents (é è à ù ç œ î ë, É À Ç)
and « » were checked by rendering them.

| Font | Files | Used in | Licence | Source |
| --- | --- | --- | --- | --- |
| Pixelify Sans | `pixelify-sans.woff2` | A, titles | SIL OFL 1.1 | https://github.com/eifetx/Pixelify-Sans |
| Figtree | `figtree.woff2` | A, text | SIL OFL 1.1 | https://github.com/erikdkennedy/figtree |
| Jersey 15 | `jersey-15.woff2` | B, titles | SIL OFL 1.1 | https://github.com/scfried/soft-type-jersey |
| Alegreya Sans | `alegreya-sans-400.woff2`, `alegreya-sans-700.woff2` | B, text | SIL OFL 1.1 | https://github.com/huertatipografica/Alegreya-Sans |
| Departure Mono | `departure-mono.woff2` | C, titles | SIL OFL 1.1 | https://github.com/rektdeckard/departure-mono |
| IBM Plex Sans | `ibm-plex-sans.woff2` | C, text (reserved font name "Plex") | SIL OFL 1.1 | https://github.com/IBM/plex |
| JetBrains Mono | `jetbrains-mono.woff2`, `jetbrains-mono-box.woff2` (frames and dots of a terminal) | A, B, C: code, drawn terminal | SIL OFL 1.1 | https://github.com/JetBrains/JetBrainsMono |

The OFL asks that its text and the copyright line travel with the fonts: the final
site must ship the licence file of each font it keeps. That is not done here, where
the pages are only trials.

The letters of the word "volee" in the logos are drawn in `logos/build.mjs`: they use
no font. The birds are drawn by `shared/birds.js`, the same drawing as volee's own.
