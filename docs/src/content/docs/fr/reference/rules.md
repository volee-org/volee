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

| Nom | Ce que c'est | Au départ |
| --- | --- | --- |
| `sensitive_paths` | Les fichiers qui donnent un risque élevé à un changement | aucun |
| `migration_paths` | Les fichiers qui changent une base de données. Ils donnent un risque élevé | `**/migrations/**`, `**/migrate/**` |
| `dependency_paths` | Les fichiers qui listent les paquets du projet. Ils donnent un risque moyen au moins | `package.json`, `Cargo.toml`, leurs fichiers de verrouillage, et ceux de Python, Go, PHP et Ruby |
| `size` | Les tailles à partir desquelles un changement a un risque moyen ou élevé | plus bas |
| `review` | Le modèle de la relecture et le nombre de relecteurs | plus bas |
| `auto_merge` | `true` : un changement à faible risque peut être fusionné tout seul, dans les projets de `auto_merge_repos` | `false` |
| `auto_merge_repos` | [Les projets où volee peut fusionner tout seul](#fusionner-tout-seul). Dans votre propre fichier seulement | aucun |
| `trust_repo_rules` | `true` : volee fait confiance au fichier de règles de tous les projets. Dans votre propre fichier seulement | `false` |
| `trusted_repos` | Les projets dont volee suit le fichier de règles en confiance. Dans votre propre fichier seulement | aucun |
| `editors` | [Vos éditeurs](#les-éditeurs). Dans votre propre fichier seulement | aucun |
| `held_question_timeout` | La durée d'attente d'une question, si le lien avec l'agent date d'avant volee 0.20 | `"10m"` |

Dans un chemin, `*` reste dans un dossier, `**` en traverse plusieurs et `?` est un seul caractère. Un nom sans `/`, comme
`Cargo.lock`, est trouvé partout. Un `/` à la fin veut dire tout ce qui est dedans.

### size

| Nom | Ce que c'est | Au départ |
| --- | --- | --- |
| `medium_lines` | Lignes ajoutées et retirées à partir desquelles le risque est moyen | `200` |
| `high_lines` | Lignes ajoutées et retirées à partir desquelles le risque est élevé | `800` |
| `medium_files` | Fichiers changés à partir desquels le risque est moyen | `10` |
| `high_files` | Fichiers changés à partir desquels le risque est élevé | `30` |
| `untested_lines` | Lignes à partir desquelles le risque est moyen quand aucun test n'a changé | `50` |

### review

| Nom | Ce que c'est | Au départ |
| --- | --- | --- |
| `model` | Le modèle qui relit un travail fini, tout seul ou quand vous tapez `r` | `"haiku"` |
| `reviewers` | Le nombre de relecteurs. `0` : pas de relecture | `1` |
| `high_reviewers` | Le nombre de relecteurs quand le risque est élevé | `2` |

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
| `finished(facts)` | `true` quand le travail compte comme fini |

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
| `base` | La branche où ce travail doit revenir |
| `files` | Une liste. Chaque fichier a `path`, `added` et `removed` |
| `added`, `removed` | Les lignes ajoutées, les lignes retirées |
| `lines` | Les lignes ajoutées et retirées, ensemble |
| `file_count` | Le nombre de fichiers changés |
| `commits` | Le nombre de commits que la branche de base n'a pas |
| `tests_touched` | `true` si un test a changé |
| `migrations` | `true` si une base de données change |
| `agent` | L'agent qui a fait le changement, comme `claude` |
| `developer` | La personne qui regarde le changement |

### Ce que reçoit `finished`

| Champ | Ce que c'est |
| --- | --- |
| `stopped_last` | L'agent a fini son tour et n'a rien fait depuis |
| `busy` | L'agent travaille ou attend une réponse |
| `commits` | Le nombre de commits que la branche de base n'a pas |
| `unique_commits` | Parmi ces commits, ceux qui apportent quelque chose que la branche de base n'a pas |
| `merged` | Le travail est déjà dans la branche de base |

Sans fonction de votre part, un travail est fini quand l'agent n'est pas occupé, qu'il a fini son tour et qu'il a au
moins un commit qui apporte quelque chose que la base n'a pas.

### Ce que vous pouvez appeler

| Fonction ou valeur | Ce qu'elle fait |
| --- | --- |
| `volee.api` | La version de ces fonctions : `1` |
| `volee.glob(pattern, path)` | Dit si un chemin correspond à un motif |
| `volee.touches(change, patterns)` | Donne le premier fichier du changement qui correspond à un motif, ou rien |
| `volee.settings()` | Donne les réglages, une fois tous les fichiers lus |
| `volee.default.risk(change)` | Donne la réponse de la règle d'origine sur le risque, avec ses raisons |
| `volee.default.review(risk)` | Donne la réponse de la règle d'origine sur la relecture |
| `volee.default.auto_merge(risk)` | Donne la réponse de la règle d'origine sur la fusion |

Votre fichier peut aussi lire le résultat des fichiers précédents, avec `local base = ...` sur sa première ligne.

Une règle ne fait que décider : elle ne peut ni lire un fichier, ni lancer un programme, ni aller sur le réseau. Elle
dispose des modules Lua `table`, `string`, `utf8` et `math`, et de `os.time`, `os.clock` et `os.date`. Une règle qui prend plus d'une demi-seconde,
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
- C'est jugé quand l'agent a fini, et le Journal donne votre raison.
- **Il lui faut les vérifications de la pull request.** La fusion est refusée quand une vérification échoue ou est
  illisible, et attend tant qu'elles tournent. Des vérifications réussies sont lues deux fois, à une minute d'écart,
  et le Journal dit une fois qu'il attend. Juste après un push, volee attend deux minutes avant de dire qu'un projet
  n'a pas de vérifications.
- **Dans un projet qui [déclare une vérification](signs.md#la-preuve-dun-travail)**, seul ce qui est `tested on this
  result` est fusionné.
- **[Les bonnes pratiques](../guides/good-practice.md#la-fusion-automatique) décident par projet.** Un projet de cette
  liste est fusionné comme avant jusqu'à ce que vous choisissiez quelque chose pour `auto_merge` dans ce projet.

Une vérification listée pour la première fois plus d'une minute après la réussite des autres n'est pas attendue, sauf
si votre hébergeur de code l'exige : c'est une limite connue.

Pour l'arrêter sur un projet, retirez-le de la liste. La fusion elle-même est [celle que vous faites avec
`m`](../guides/read-and-merge.md#fusionner).

## Le fichier d'un projet

Le fichier d'un projet est du code arrivé avec le projet. volee ne lui fait pas confiance et décide deux fois : avec lui, et
sans lui.

- Des deux risques, le **plus élevé** est gardé. Un projet peut relever le risque, jamais l'abaisser.
- Il ne peut jamais laisser une fusion se faire toute seule.
- Ses `editors` sont ignorés : un éditeur est une commande lancée sur votre machine.
- Le reste s'applique : les tailles, le modèle de la relecture et le nombre de relecteurs. **Un projet peut donc
  désactiver sa propre relecture.** Ses changements vous arrivent alors sans l'avis d'une IA.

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
lisent. L'écran donne le fichier et la ligne. Si une seule fonction échoue, cette prudence ne s'applique qu'à sa réponse. Pour
`finished`, c'est la règle d'origine qui répond.

Un nom que volee ne connaît pas est un avertissement.
