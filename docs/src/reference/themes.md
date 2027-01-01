# Themes

How to choose one: [the interface](../guide/interface.md#themes).

| Name | Id | For |
| --- | --- | --- |
| Follow the terminal | `auto` | Classic on a dark terminal, Catppuccin Latte on a light one |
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

## The themes of an installed Rex.app

On macOS, when Rex.app is in `~/Applications` or `/Applications`, volee also
offers the dark and light themes chosen in Rex: `rex` (follows the terminal),
`rex-dark` and `rex-light`. They are read from the application and from its
preferences each time volee starts. Rex is a commercial application and its
theme file carries no licence, so volee ships none of its colors or theme
names, and writes none of them to disk.

Without Rex, or when its theme file cannot be read (a future version may change
it), the three entries stay listed with the reason and cannot be chosen. A
`config.lua` or a `tui.json` that names one then follows the terminal, and
volee says so when it starts.

## Licences of the palettes

The color values volee ships come from these projects, all under the MIT
License.

{{#include ../../../THIRD-PARTY-NOTICES.md:palettes}}
