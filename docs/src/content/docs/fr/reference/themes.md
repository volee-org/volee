---
title: Les thèmes
description: Les thèmes de volee, comment en choisir un, et d'où viennent leurs couleurs.
---

Tapez `espace`, `u`, `t`. Chaque thème s'affiche à mesure que vous avancez, `↵` le garde, `esc` revient au précédent.
Depuis un terminal :

```sh
volee theme ls
volee theme set nord
```

| Nom | À écrire | Pour un terminal |
| --- | --- | --- |
| Suivre le terminal | `auto` | Sombre ou clair : Classic, ou Catppuccin Latte |
| Classic | `classic` | sombre |
| Catppuccin Latte | `catppuccin-latte` | clair |
| Catppuccin Frappé | `catppuccin-frappe` | sombre |
| Catppuccin Macchiato | `catppuccin-macchiato` | sombre |
| Catppuccin Mocha | `catppuccin-mocha` | sombre |
| Tokyo Night | `tokyo-night` | sombre |
| Tokyo Night Light | `tokyo-night-light` | clair |
| Gruvbox Dark | `gruvbox-dark` | sombre |
| Gruvbox Light | `gruvbox-light` | clair |
| Nord | `nord` | sombre |
| Dracula | `dracula` | sombre |

Le fond reste celui de votre terminal. Dans la fenêtre des thèmes, `b` passe au fond du thème.

Un thème écrit dans [`config.lua`](../../reference/settings.md#at-the-top) l'emporte sur celui que vous choisissez ici. Avec la variable
`NO_COLOR`, volee n'a aucune couleur.

## Avec Rex sur votre Mac

Si l'application Rex est installée, trois thèmes de plus suivent ce que vous y avez choisi : `rex`, `rex-dark` et
`rex-light`. volee les lit dans l'application à chaque démarrage, et n'en garde pas de copie.

## D'où viennent les couleurs

Ces projets sont sous licence MIT. Leurs mentions sont dans
[THIRD-PARTY-NOTICES.md](../../../../../../THIRD-PARTY-NOTICES.md) (en anglais).

| Thèmes | Projet |
| --- | --- |
| Catppuccin, et Classic, qui est Mocha avec un second texte plus clair | [catppuccin/palette](https://github.com/catppuccin/palette) |
| Tokyo Night | [tokyo-night/tokyo-night-vscode-theme](https://github.com/tokyo-night/tokyo-night-vscode-theme) |
| Gruvbox | [morhetz/gruvbox](https://github.com/morhetz/gruvbox) |
| Nord | [nordtheme/nord](https://github.com/nordtheme/nord) |
| Dracula | [dracula/dracula-theme](https://github.com/dracula/dracula-theme) |
