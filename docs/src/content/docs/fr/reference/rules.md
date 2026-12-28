---
title: Les règles
description: Comment volee décide de l'attention qu'un changement demande, et comment le changer avec un fichier.
---

Quand un agent finit, volee dit si son changement est risqué : faible, moyen ou élevé. De ce risque dépendent le modèle et
le nombre de relecteurs, et si une fusion peut se faire sans vous. volee a ses propres règles pour en décider. Vous pouvez
les changer avec un fichier en Lua, un petit langage souvent utilisé pour les réglages.

En voici un pour une boutique, où les paiements et la connexion demandent toujours de l'attention :

```lua
return {
  sensitive_paths = { "src/payments/**", "src/auth/**" },
  size = { medium_lines = 150, high_lines = 600 },
}
```

## Deux fichiers

| Fichier | Pour qui |
| --- | --- |
| `<project>/.volee/rules.lua` | Tous ceux qui travaillent sur ce projet. Il fait partie de ses commits |
| `~/.config/volee/rules.lua` | Vous, sur tous vos projets |

Les deux sont facultatifs, et volee les relit quand ils changent. Il applique d'abord ses règles d'origine, puis le fichier
du projet, puis le vôtre :

- une valeur remplace la précédente ;
- `size` et `review` se changent ligne par ligne ;
- une liste remplace toute la liste d'avant. Une liste vide l'efface ;
- `editors` ajoute à la liste. Un même nom remplace.

Le fichier d'un projet est écrit par quelqu'un d'autre. [Ce qu'il ne peut pas faire](#le-fichier-dun-projet)

## Les réglages

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `sensitive_paths` | aucun | Les fichiers qui donnent un risque élevé à un changement |
| `migration_paths` | `**/migrations/**`, `**/migrate/**` | Les changements d'une base de données : risque élevé |
| `dependency_paths` | `package.json`, `Cargo.toml`, leurs fichiers de verrouillage, et ceux de Python, Go, PHP et Ruby | Risque moyen au moins |
| `size` | plus bas | À partir de quelle taille un changement est moyen ou élevé |
| `review` | plus bas | Le modèle et le nombre de relecteurs |
| `auto_merge` | `false` | `true` : un changement à faible risque peut être fusionné tout seul, dans les projets que vous listez |
| `auto_merge_repos` | aucun | [Ces projets](#fusionner-tout-seul). Dans votre propre fichier seulement |
| `trust_repo_rules` | `false` | Fait confiance au fichier de tous les projets. Dans votre propre fichier seulement |
| `trusted_repos` | aucun | Fait confiance au fichier de ces projets. Dans votre propre fichier seulement |
| `editors` | aucun | [Vos éditeurs](#les-éditeurs). Dans votre propre fichier seulement |
| `held_question_timeout` | `"10m"` | Combien de temps attend une question, pour un lien avec l'agent plus ancien que volee 0.20 |

Dans un chemin, `*` reste dans un dossier, `**` en traverse plusieurs et `?` est un seul caractère. Un nom sans `/`, comme
`Cargo.lock`, est trouvé partout. Un `/` à la fin veut dire tout ce qui est dedans.

### size

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `medium_lines` | `200` | Le nombre de lignes ajoutées et retirées à partir duquel un changement est moyen |
| `high_lines` | `800` | À partir duquel il est élevé |
| `medium_files` | `10` | Le nombre de fichiers changés à partir duquel il est moyen |
| `high_files` | `30` | À partir duquel il est élevé |
| `untested_lines` | `50` | Le nombre de lignes à partir duquel il est moyen quand aucun test n'a changé |

### review

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `model` | `"haiku"` | Le modèle d'un relecteur |
| `reviewers` | `1` | Combien. `0` pour aucun |
| `high_reviewers` | `2` | Combien quand le risque est élevé |

### Les éditeurs

```lua
editors = {
  { name = "nvim", kind = "terminal", cmd = "nvim +{line} {file}" },
  { name = "code", kind = "external", cmd = "code -g {file}:{line}" },
}
```

| Nom | Ce que c'est |
| --- | --- |
| `name` | Le nom sous lequel vous le choisissez |
| `kind` | `"terminal"`, ou `"external"` pour un programme qui a sa propre fenêtre |
| `cmd` | La commande. `{file}`, `{line}`, `{dir}` et `{repo}` sont remplis |

Si [`config.lua`](settings.md#editors) a une liste d'éditeurs, c'est elle qui sert.

## Écrire une règle à vous

Quand ces réglages ne suffisent pas, écrivez une fonction. Aucune n'est obligatoire.

| Fonction | Ce qu'elle rend |
| --- | --- |
| `risk(change)` | `"low"` (faible), `"medium"` (moyen) ou `"high"` (élevé), puis une liste de raisons si vous voulez |
| `review(change, risk, reasons)` | `{ model = "sonnet", reviewers = 2 }` |
| `auto_merge(change, risk, reasons)` | `true` ou `false`, puis une raison |
| `finished(facts)` | `true` quand le travail est fini |

Celle-ci laisse la documentation à faible risque et demande de l'attention quand une base de données change sans test :

```lua
return {
  risk = function(change)
    if volee.touches(change, "docs/**") and change.file_count == 1 then
      return "low", { "documentation only" }
    end
    if change.migrations and not change.tests_touched then
      return "high", { "the database changes, and no test does" }
    end
    return volee.default.risk(change)
  end,
}
```

### Ce que contient un changement

| Champ | Ce que c'est |
| --- | --- |
| `repo` | Le projet |
| `branch` | La branche du travail |
| `base` | La branche où il revient |
| `files` | Une liste. Chaque fichier a `path`, `added` et `removed` |
| `added`, `removed` | Les lignes ajoutées, les lignes retirées |
| `lines` | Les deux ensemble |
| `file_count` | Le nombre de fichiers |
| `commits` | Le nombre de commits que la base n'a pas |
| `tests_touched` | Si un test a changé |
| `migrations` | Si une base de données change |
| `agent` | Qui l'a fait, comme `claude` |
| `developer` | Qui le regarde |

### Ce que reçoit `finished`

| Champ | Ce que c'est |
| --- | --- |
| `stopped_last` | L'agent a fini son tour et n'a rien fait depuis |
| `busy` | Il travaille, ou attend une réponse |
| `commits` | Le nombre de commits que la base n'a pas |
| `unique_commits` | Parmi eux, combien apportent quelque chose que la base n'a pas |
| `merged` | Le travail est déjà dans la base |

Sans fonction de votre part, un travail est fini quand l'agent n'est pas occupé, qu'il a fini son tour et qu'il a au
moins un commit qui apporte quelque chose que la base n'a pas.

### Ce que vous pouvez appeler

| Fonction ou valeur | Ce qu'elle fait |
| --- | --- |
| `volee.api` | La version de ces fonctions : `1` |
| `volee.glob(pattern, path)` | Dit si un chemin correspond |
| `volee.touches(change, patterns)` | Le premier fichier qui correspond, ou rien |
| `volee.settings()` | Les réglages, une fois tous les fichiers lus |
| `volee.default.risk(change)` | La réponse de la règle d'origine, avec ses raisons |
| `volee.default.review(risk)` | Pareil, pour la relecture |
| `volee.default.auto_merge(risk)` | Pareil, pour la fusion |

Votre fichier reçoit aussi ce que les fichiers d'avant ont dit, avec `local base = ...` sur sa première ligne.

Une règle ne fait que décider : elle ne peut ni lire un fichier, ni lancer un programme, ni aller sur le réseau. De Lua, elle
a `table`, `string`, `utf8`, `math`, ainsi que `os.time`, `os.clock` et `os.date`. Celle qui prend plus d'une demi-seconde,
10 millions d'étapes ou 16 Mo de mémoire est arrêtée.

## Fusionner tout seul

volee ne fusionne jamais sans vous, sauf si vous le demandez deux fois, dans votre **propre** fichier : par une règle, et par
la liste des projets où il en a le droit.

```lua
return {
  auto_merge_repos = { "~/code/docs" },
  auto_merge = function(change, risk)
    return risk == "low", "low risk, in the documentation"
  end,
}
```

- Nommez chaque projet par son propre dossier, pas par la copie d'un agent.
- **Un changement à haut risque n'est jamais fusionné tout seul**, quoi que dise la règle.
- Rien n'est fusionné sur une base que volee a [devinée](settings.md#la-branche-de-base).
- Cela se fait une seule fois, quand l'agent a fini, et le Journal donne votre raison.

Pour l'arrêter sur un projet, retirez-le de la liste. La fusion elle-même est [celle que vous faites avec
`m`](../guides/read-and-merge.md#fusionner).

## Le fichier d'un projet

Le fichier d'un projet est du code arrivé avec le projet. volee ne lui fait pas confiance et décide deux fois : avec lui, et
sans lui.

- Des deux risques, le **plus élevé** est gardé. Un projet peut demander plus d'attention, jamais moins.
- Il ne peut jamais laisser une fusion se faire toute seule.
- Ses `editors` sont ignorés : un éditeur est une commande lancée sur votre machine.
- Le reste s'applique : le modèle de la relecture, les tailles.

Pour faire confiance à l'un d'eux, dites-le dans votre propre fichier :

```lua
return {
  trusted_repos = { "~/code/shop" },
}
```

`trust_repo_rules = true` fait confiance à tous. Dans les deux cas, ses éditeurs restent ignorés, et il ne peut toujours pas
s'ajouter lui-même à `auto_merge_repos`.

## Quand un fichier est faux

volee choisit la prudence : tous les changements sont à haut risque, rien n'est fusionné tout seul et deux relecteurs au moins
lisent. L'écran donne le fichier et la ligne. Si une seule fonction échoue, seule sa réponse est remplacée ainsi, sauf pour
`finished`, où c'est la règle d'origine qui répond.

Un nom que volee ne connaît pas est un avertissement.
