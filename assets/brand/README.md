# Brand assets

The name comes from the French *volée*: a flight of birds moving together. The
logo is one of them, on its branch: the bird with a crest, the lead, as volee
draws it in its oak.

## Files

| File | Use |
| --- | --- |
| `mark-dark.svg`, `mark-light.svg` | The bird alone. |
| `wordmark-dark.svg`, `wordmark-light.svg` | The bird and the name: README header, slides, posts. |
| `icon.svg` | The bird on a dark tile: app icon, and icon of the site. |
| `avatar.svg`, `avatar.png` | Square avatar, 512 x 512 px, for platforms that round or crop avatars themselves (GitHub, chat apps). |
| `social-preview.png` | The card of the repository and of the site, 1280 x 640 px. |
| `build.mjs` | Draws all of these, and the copies the site uses. |

Files ending in `-dark` go on dark backgrounds and files ending in `-light` on
light ones. On GitHub, switch between them with a `<picture>` element:

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-dark.svg">
  <img alt="volee" src="assets/brand/wordmark-light.svg" width="360">
</picture>
```

## Colors

| Role | On dark | On light |
| --- | --- | --- |
| Bird | `#cba6f7` | `#7a3fc4` |
| Crest and beak | `#f9e2af` | `#b06a00` |
| Eye | `#14101f` | `#ffffff` |
| Leg | `#d89a57` | `#8a5a34` |
| Branch | `#b98a5c` | `#7d5236` |
| Name | `#f3ecff` | `#2c1f4a` |
| Tile of the icon | `#1d1a38` | the same |

## Usage rules

- Write the name in lowercase, even at the start of a sentence: volee.
- Use the files as they are. Do not recolor, stretch, rotate or outline the
  bird, and add no shadow or gradient.
- Use the `-dark` files on dark backgrounds and the `-light` files on light
  ones. On a photo or a busy background, use `icon.svg`.
- The bird is made of 16 x 16 square pixels: show it at a whole multiple of
  that size when you can, so that every pixel stays square.
- Leave clear space around the bird and the wordmark of at least half the
  height of the bird.
- The letters of the wordmark are drawn, not typed: no font is needed. Do not
  set "volee" next to the bird in another typeface.

## Editing

The pixels are written as text at the top of `build.mjs`. Change them there, then:

```sh
node assets/brand/build.mjs
```

It needs Node.js and nothing else. It also writes the icons and the card of the
site in `docs/public`. The organization profile in
[volee-org/.github](https://github.com/volee-org/.github) keeps its own copy of
the wordmarks: update it when the wordmarks change.
