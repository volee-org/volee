---
title: Les réglages
description: Tous les réglages de volee, leur valeur de départ et les façons de les changer.
---

Tout marche sans aucun réglage. Pour changer quelque chose, il y a trois façons :

- **dans volee** : tapez `,`. Vous y trouvez les réglages que l'on change le plus, et chaque changement
  s'applique aussitôt ;
- **depuis un terminal** : `volee config set` change les mêmes réglages, sauf un ;
- **dans un fichier**, `~/.config/volee/config.lua`. Il en propose davantage et l'emporte sur les deux autres.

<!-- re-read with the next release: config.lua no longer wins. What you choose in volee wins over it, both are shown,
r goes back to the file, and volee never writes that file. A line held by config.lua will say "Written in config.lua.
What you choose here wins over it:", with the keys "←→ change   e open it". A line chosen over it will say "Chosen in
volee; config.lua says "on": r to go back to it.", with "←→ change   r config.lua   e open it". Elsewhere the key
stays "r default". -->

volee crée `config.lua` quand il n'y en a pas, pendant le premier démarrage ou avec `volee config init`. Il ne modifie
jamais un fichier qui existe. Un réglage écrit dans ce fichier ne peut plus être changé dans volee, qui le dit sur sa
ligne.

## Un exemple

```lua
return {
  repos = {
    shop = { path = "~/code/shop", base = "develop", merge = "squash" },
  },
  review = { auto = false },
  sound = { quiet_hours = "22:00-08:00" },
  theme = "nord",
}
```

`volee config init` écrit un fichier où chaque réglage est expliqué. `volee config check` dit si le vôtre est juste. Un nom
que volee ne connaît pas est une erreur, montrée avec sa ligne : une faute de frappe ne passe donc jamais pour un réglage.
Tant que vous ne l'avez pas corrigée, volee garde ce que le fichier disait avant, ou les valeurs de départ s'il vient de
démarrer.

Les réglages de [la partie suivante](#les-réglages-que-vous-pouvez-changer-dans-volee) prennent effet en deux secondes. Pour les autres,
relancez la partie de volee qui tourne en arrière-plan. Vos agents continuent :

```sh
volee daemon stop && volee daemon start
```

## Les réglages que vous pouvez changer dans volee

Avec `,`, ou avec `volee config set <name> <value>`.

| Nom | Ce que c'est | Au départ |
| --- | --- | --- |
| `lead.answers` | [Le lead répond pour vous](../guides/work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous). Pas avec `volee config set` | désactivé |
| `review.auto` | La relecture automatique : une IA relit chaque travail fini, sans que vous le demandiez. `on` (activée) ou `off` (éteinte) | activée, sauf si vous avez choisi le contraire au premier démarrage |
| `reports` | Quand un agent finit, l'agent qui le dirige est réveillé (`wake`), l'apprend à son prochain tour (`wait`) ou n'en sait rien (`none`) | `wake` |
| `sound.enabled` | Les sons | activé |
| `sound.volume` | Le volume, de 0 à 100 | 70 |
| `sound.question` | Le son d'une question, ou `none` | un son |
| `sound.permission` | Le son d'une demande d'autorisation, ou `none` | `none` |
| `sound.opinion` | Le son d'une demande d'avis, ou `none` | `none` |
| `sound.finished` | Le son d'un travail fini, ou `none` | `none` |
| `notifications` | Une notification quand vous ne regardez pas volee (`unseen`), quand il est fermé (`closed`), ou jamais (`none`) | `unseen` |
| `sound.remind_after` | Le nombre de minutes avant que volee vous rappelle ce qui attend. `0` pour jamais | 30 |
| `sound.quiet_hours` | Des heures sans son ni notification, comme `22:00-08:00` | aucune |
| `theme` | [Les couleurs](themes.md) | `auto` |
| `animations` | Ce qui bouge à l'écran | activé |
| `birds_after` | Au bout de combien de minutes viennent [les oiseaux](../guides/birds.md) : 1, 5, 10, 30 ou `never` | 5 |
| `birds.feathers` | `swallow` (hirondelle), `pompon` ou `nightingale` (rossignol). Pas dans `config.lua` | `swallow` |

<!-- re-read with the next release: the automatic review is off until you choose it on a new installation, and an installation that already runs keeps it on. -->

Par exemple, pour éteindre la relecture automatique :

```sh
volee config set review.auto off
```

<!-- re-read with the next release: `volee config ls` will print a second line, "chosen in volee; config.lua says on,
line 12". `volee config check` will say "what is chosen in volee over a line of this file wins". The line "config.lua
sets sound.volume, which wins: change it there" goes away: the setting changes, and `sound set` no longer refuses a
key of config.lua. `volee sound status` will say "(config.lua holds the rest, key by key)". For the birds and their
delay, the window will say "…: what you keep here wins over it." -->

`volee config ls` affiche ces réglages et dit d'où vient chaque valeur. Aucun agent ne peut les changer : volee regarde
qui l'appelle.

:::caution
Un agent qui peut lancer n'importe quelle commande sur votre machine peut quand même modifier `config.lua`, comme tous vos
fichiers. [Ce que volee ne peut pas faire pour vous](../start/security.md)
:::

## Les parties de config.lua

Le reste de cette page a un titre pour chaque partie du fichier. Un nom seul dans un tableau appartient à la partie : `auto`,
sous `review`, s'écrit `review = { auto = false }`.

### En haut du fichier

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `theme` | `auto` | Un nom de `volee theme ls` |
| `animations` | `true` | `false` pour un écran immobile |
| `birds_after` | `5` | En minutes : `1`, `5`, `10`, `30` ou `"never"` |
| `diff` | demande | Ce qu'ouvre `d` : `"delta"`, `"lazygit"`, `"nvim"` (avec `diffview.nvim`), ou une commande à vous, qui reçoit `{base}`, `{branch}` et `{dir}` |
| `mouse.copy` | celle du système | La commande qui reçoit un texte que vous sélectionnez. `"terminal"` laisse votre terminal copier |
| `mouse.open` | celle du système | La commande qui ouvre une adresse web |

Par SSH, volee copie à travers votre terminal et copie une adresse au lieu de l'ouvrir.

### repos

Une entrée pour chaque projet que vous voulez nommer. volee voit vos agents où qu'ils travaillent : une entrée ne donne qu'un
nom et des réglages. Les projets ajoutés avec `volee repos add` n'ont besoin de rien ici.

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `path` | obligatoire | Le dossier du projet. `~` est accepté |
| `base` | volee la trouve | La branche à laquelle le travail est comparé et dans laquelle il est fusionné |
| `merge` | la première que permet votre hébergeur de code | Comment une pull request est fusionnée : `"merge"`, `"squash"` ou `"rebase"` |
| `versions` | volee le devine | `true` si une correction va dans la [prochaine version](../guides/run-a-mission.md#préparer-une-version). Au départ, oui quand la dernière étiquette ressemble à `v1.2.3` |

#### La branche de base

La branche de base est celle où votre travail revient, `main` le plus souvent. volee prend la première de cette liste :

1. `repos.<name>.base` ;
2. la branche que suit celle de l'agent ;
3. la branche d'où elle est partie, si git s'en souvient ;
4. la branche ouverte dans votre propre dossier, si elle contient le commit de départ ;
5. la branche par défaut de `origin` ;
6. une supposition.

Une supposition affiche `(guess)` à l'écran, et rien n'est jamais fusionné tout seul sur une supposition. Écrivez `base` pour
trancher.

### review

La relecture est celle de Claude Code, `/code-review`. Elle ne fait que lire et utilise votre compte.

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `auto` | `true` | La relecture automatique. `false` : un travail n'est relu que quand vous tapez `r` |
| `enabled` | `true` | `false` : aucune relecture, même avec `r` |
| `timeout` | `300` | Le temps que peut prendre une relecture, en secondes |
| `concurrency` | `1` | Le nombre de relectures en même temps |

Le modèle et le nombre de relecteurs sont dans les [règles](rules.md#review).

### lead

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `answers` | `false` | `true` : un lead peut répondre, à votre place, aux questions des agents sous ses ordres |

**Son oui vaut alors le vôtre, même pour publier ou installer.** Le Journal dit qui a répondu. C'est
toujours vous qui répondez aux demandes d'autorisation : volee n'accepte cette réponse d'aucun agent.

### reports

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `enabled` | `true` | Quand un agent finit, échoue ou demande quelque chose, l'agent qui le dirige l'apprend |
| `wake` | `true` | `false` : l'agent qui dirige l'apprend à son prochain tour, sans être réveillé |

### claude

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `command` | `"claude"` | Où est le programme `claude`, si volee ne le trouve pas |
| `best` | `"opus"` | Le modèle d'un agent que vous lancez pour écrire du code, relire ou analyser |
| `light` | `"haiku"` | Le modèle d'un agent que vous lancez pour ranger ou préparer |

volee choisit entre les deux [quand vous n'en nommez pas](commands.md#le-modèle-que-volee-choisit). La relecture d'un
travail fini a [son propre modèle](rules.md#review).

### descriptions

Chaque agent a une ligne qui dit à quoi il sert. Un petit modèle l'écrit une fois, d'après la tâche, et utilise votre compte.

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `enabled` | `true` | `false` : les agents n'ont pas cette ligne |
| `model` | `true` | `false` : la ligne est la première phrase de la tâche, et aucun modèle n'est appelé |
| `language` | la vôtre | La langue de la ligne, en toutes lettres et en anglais : `"french"` |
| `model_name` | `"haiku"` | Le modèle qui écrit la ligne |
| `timeout` | `90` | Le temps que ce modèle peut prendre, en secondes |

### sound

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `enabled` | `true` | `false` : jamais de son |
| `volume` | `70` | De 0 à 100 |
| `name` | un pour chaque cas | Le même son pour tous les cas : un nom de `volee sound ls`, ou un fichier |
| `question` | activé | Une question, ou un agent dont les mots disent qu'il vous attend |
| `permission` | désactivé | Une demande d'autorisation |
| `opinion` | désactivé | Un agent aimerait votre avis, mais continue. Sonne une fois, sans rappel |
| `finished` | désactivé | Un travail fini et pas fusionné |
| `remind_after` | `30` | Le nombre de minutes avant que volee sonne de nouveau, une seule fois, pour ce qui attend encore. `0` pour jamais |
| `quiet_hours` | aucune | `"22:00-08:00"` : ni son ni notification. À la fin, un seul son pour tout ce qui attend |
| `notify_unfocused` | `true` | La notification vient aussi quand volee est ouvert et que vous regardez ailleurs |
| `player` | celui du système | Une commande qui joue le son : elle reçoit le fichier et le volume. `"none"` ne joue rien |

Chacun des quatre cas a deux réglages à lui, `enabled` et `name` :

```lua
sound = {
  permission = { enabled = true, name = "Ping" },
}
```

Plusieurs questions qui arrivent ensemble ne sonnent qu'une fois.

### notifications

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `enabled` | `true` | Une notification de votre système quand un agent attend et que vous ne regardez pas volee |

### editors

Ce qu'ouvrent `e` et `E`. S'il y en a plusieurs, volee demande lequel. S'il n'y en a aucun, il prend ceux de vos propres
[règles](rules.md#les-éditeurs), puis `nvim`.

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `name` | obligatoire | Le nom sous lequel vous choisissez l'éditeur |
| `where` | `"pane"` | `"pane"` pour un programme du terminal, `"app"` pour un programme qui a sa propre fenêtre |
| `open` | obligatoire | La commande qui ouvre un fichier. volee remplace `{file}` et `{line}` |
| `open_dir` | d'après `open` | La commande qui ouvre un dossier. volee remplace `{dir}` |

```lua
editors = {
  { name = "nvim", where = "pane", open = "nvim +{line} {file}", open_dir = "nvim {dir}" },
  { name = "vscode", where = "app", open = "code -g {file}:{line}", open_dir = "code {dir}" },
}
```

### view

Les touches que volee garde pour lui pendant que vous écrivez à un agent. Toutes les autres vont à l'agent.

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `back` | `"ctrl+q"` | Arrête d'écrire, puis ferme la conversation |
| `requests` | aucune | Ouvre ce qui vous attend ailleurs, sans quitter le texte d'abord |

Une touche, c'est `ctrl` ou `alt` avec une autre, comme `"alt+n"`.

### prepare

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `minutes` | `15` | Le temps que peut prendre [la préparation d'une copie](../guides/give-work.md#savoir-où-il-travaille) avant que volee l'arrête |

### disk

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `warn_below` | `20` | L'espace libre, en gigaoctets, sous lequel volee vous prévient. `0` pour jamais |

### history

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `days` | `14` | Le nombre de jours pendant lesquels volee garde le détail de ce que vos agents lui ont envoyé. `0` pour toujours |

Ce que vous avez décidé est gardé, quel que soit son âge : le Journal, les missions, les questions et leurs réponses. Le
texte des anciennes commandes et des messages entre agents s'efface.

### hooks

Par où votre agent joint volee.

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `port` | `47835` | Le port sur votre machine, jamais ouvert au réseau. S'il est pris, volee en trouve un autre |
| `permission_timeout` | `3600` | Combien de secondes une autorisation attend dans volee. Une question [attend plus longtemps](../start/how-it-works.md#cinq-mots) |

Après un changement, relancez `volee agents setup`.

### agents

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `poll_interval` | `5` | Le nombre de secondes entre deux lectures de la liste de vos sessions. 1 au moins |

`messages` et `git`, deux parties d'anciennes versions, sont acceptées, mais sans effet.

## Les fichiers

| Fichier, dans `~/.config/volee` | Ce qu'il contient | Qui l'écrit |
| --- | --- | --- |
| `config.lua` | Vos réglages | Vous. volee le crée s'il n'existe pas |
| `rules.lua` | Vos [règles](rules.md) | Vous |
| `settings.json` | Ce que vous avez choisi avec `,` | volee |
| `tui.json` | Le thème et les oiseaux | volee |
| `sound.json` | Les sons | volee |
| `repos.json` | Les projets que vous avez ajoutés | volee |

Dans la fenêtre des thèmes, `b` change `background`, dans `tui.json` : `"terminal"` ou `"theme"`.

Si volee ne peut pas lire un de ses fichiers, il le dit, le laisse tel quel et choisit la prudence : aucun son, pas de
relecture automatique (sauf s'il se souvient que vous l'avez choisie), et le lead ne répond pas pour vous.
