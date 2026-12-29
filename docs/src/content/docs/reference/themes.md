---
title: Themes
description: The themes of volee, how to choose one, and where their colors come from.
---

Press `space`, `u`, `t`. Each theme shows as you move, `↵` keeps it, `esc` goes back to the one before.
From a shell:

```sh
volee theme ls
volee theme set nord
```

| Name | To write | For a terminal |
| --- | --- | --- |
| Follow the terminal | `auto` | Dark or light: Classic, or Catppuccin Latte |
| Classic | `classic` | dark |
| Catppuccin Latte | `catppuccin-latte` | light |
| Catppuccin Frappé | `catppuccin-frappe` | dark |
| Catppuccin Macchiato | `catppuccin-macchiato` | dark |
| Catppuccin Mocha | `catppuccin-mocha` | dark |
| Tokyo Night | `tokyo-night` | dark |
| Tokyo Night Light | `tokyo-night-light` | light |
| Gruvbox Dark | `gruvbox-dark` | dark |
| Gruvbox Light | `gruvbox-light` | light |
| Nord | `nord` | dark |
| Dracula | `dracula` | dark |

The background stays the one of your terminal. In the window of the themes, `b` changes to the
background of the theme.

<!-- re-read with the next release: config.lua no longer wins. What you choose in volee wins over it, both are shown,
r goes back to the file, and volee never writes that file. The window of the themes will say "config.lua sets theme =
"nord": the one you keep here wins over it." `volee theme ls` will say "…: `theme set` wins over it.", or "chosen in
volee; config.lua says "nord": `volee config reset theme` goes back to it." `theme set` will no longer refuse a key of
config.lua. -->

A theme written in [`config.lua`](settings.md#at-the-top) wins over the one you choose here. With the
variable `NO_COLOR`, volee has no color at all.

## With Rex on your Mac

If the app Rex is installed, three more themes follow what you chose there: `rex`, `rex-dark` and
`rex-light`. volee reads them in the app each time it starts, and keeps no copy.

## Where the colors come from

These projects are under the MIT License. Their notices are in
[THIRD-PARTY-NOTICES.md](../../../../../THIRD-PARTY-NOTICES.md).

| Themes | Project |
| --- | --- |
| Catppuccin, and Classic, which is Mocha with a brighter second text | [catppuccin/palette](https://github.com/catppuccin/palette) |
| Tokyo Night | [tokyo-night/tokyo-night-vscode-theme](https://github.com/tokyo-night/tokyo-night-vscode-theme) |
| Gruvbox | [morhetz/gruvbox](https://github.com/morhetz/gruvbox) |
| Nord | [nordtheme/nord](https://github.com/nordtheme/nord) |
| Dracula | [dracula/dracula-theme](https://github.com/dracula/dracula-theme) |
