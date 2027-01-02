---
title: Les réglages
description: Tous les réglages de volee, leur valeur de départ et les façons de les changer.
---

Tout marche sans aucun réglage. Pour changer quelque chose, il y a trois façons :

- **dans volee** : tapez `,`. Vous y trouvez les réglages que l'on change le plus, et chaque changement
  s'applique aussitôt ;
- **depuis un terminal** : `volee config set` change les mêmes réglages, sauf un ;
- **dans un fichier**, `~/.config/volee/config.lua`. Il en contient davantage.

volee crée `config.lua` quand il n'y en a pas, pendant le premier démarrage ou avec `volee config init`. Il ne modifie
jamais un fichier qui existe.

## Ce que vous choisissez dans volee l'emporte

Toutes les lignes des réglages se changent dans volee, que `config.lua` les donne ou non. Ce que vous choisissez dans
volee, ou avec `volee config set`, par-dessus une ligne de `config.lua` l'emporte à partir de là.

- **Les deux sont affichés.** La ligne dans volee et `volee config ls` donnent votre choix et ce que dit le fichier.
- **Une touche revient en arrière.** `r` sur la ligne, ou `volee config reset <name>`, retire votre choix : la ligne
  de `config.lua` vaut de nouveau, ou la valeur de départ quand le fichier ne dit rien.
- **Le fichier peut l'emporter de nouveau.** Une ligne que vous écrivez dans `config.lua` après un choix l'emporte
  jusqu'à ce que vous choisissiez de nouveau.
- **`lead.answers` est plus prudent.** Il ne compte que si vous l'avez choisi dans la fenêtre, et un « non » que vous
  écrivez dans `config.lua` après un oui est respecté. Revenir avec `r` à une ligne de `config.lua` qui laisse le lead
  répondre vous le demande d'abord.

Avant la 0.31.0, le fichier l'emportait, et un réglage écrit là ne pouvait plus être changé dans volee.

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
| `review.auto` | La relecture automatique : une IA relit chaque travail fini, sans que vous le demandiez, sur votre quota. `on` (activée) ou `off` (désactivée) | désactivée. Une installation d'avant la 0.31.0 la garde activée |
| `review.explain` | Quand [l'explication d'un changement](#lexplication-dun-changement) est écrite sans que vous la demandiez : `on_a_key` (jamais), `several_parts` (plusieurs parties) ou `always` (toujours) | `on_a_key` |
| `ai.language` | [La langue dans laquelle l'IA vous écrit](../guides/make-it-yours.md#la-langue-de-lia). Aussi avec `volee language` | une supposition |
| `reports` | Quand un agent finit, l'agent qui le dirige est réveillé (`wake`), l'apprend à son prochain tour (`wait`) ou n'en sait rien (`none`) | `wake` |
| `sound.enabled` | Les sons | activé |
| `sound.volume` | Le volume, de 0 à 100 | 70 |
| `sound.question` | Le son d'une question, ou `none` | un son |
| `sound.permission` | Le son d'une demande d'autorisation, ou `none` | `none` |
| `sound.opinion` | Le son d'une demande d'avis, ou `none` | `none` |
| `sound.finished` | Le son d'un travail fini, ou `none` | `none` |
| `notifications` | Une notification quand vous ne regardez pas volee (`unseen`), quand aucun volee n'est ouvert (`closed`), ou jamais (`none`) | `unseen` |
| `sound.remind_after` | Le nombre de minutes avant que volee vous rappelle ce qui attend. `0` pour jamais | 30 |
| `sound.quiet_hours` | Des heures sans son ni notification, comme `22:00-08:00` | aucune |
| `theme` | [Les couleurs](themes.md) | `auto` |
| `animations` | Ce qui bouge à l'écran | activé |
| `birds_after` | Au bout de combien de minutes viennent [les oiseaux](../guides/birds.md) : 1, 5, 10, 30 ou `never` | 5 |
| `birds.feathers` | `swallow` (hirondelle), `pompon` ou `nightingale` (rossignol). Pas dans `config.lua` | `swallow` |

Par exemple, pour activer la relecture automatique :

```sh
volee config set review.auto on
```

La relecture automatique désactivée ne lance plus rien, même pas une relecture qui attendait. Une relecture déjà en
cours va au bout. Réactivée, elle lit ce qui finit à partir de là : pour le reste, demandez avec `r`.

[Les bonnes pratiques](#practice) se choisissent aussi dans volee, sur leur propre page des réglages (`,` puis `tab`),
ou avec `volee practice`.

`volee config ls` affiche ces réglages et dit d'où vient chaque valeur. Aucun agent ne peut les changer : volee regarde
qui l'appelle. Un script sans terminal peut changer le thème, les animations, les oiseaux et les sons, mais ni le
rappel ni les heures de silence. Le reste demande un terminal à vous, et `lead.answers` la fenêtre ou `config.lua`.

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
| `check` | aucune | La commande qui dit si un travail sur le projet passe, lancée depuis la racine d'une copie. volee ne la lance jamais : il voit un agent la lancer, et dit avant une fusion si ce qui est livré est bien ce sur quoi elle a réussi. `volee repos check <name> "<command>"` la déclare sans ce fichier, et l'emporte |
| `versions` | volee le trouve | `true` si une correction va dans la [prochaine version](../guides/run-a-mission.md#préparer-une-version). Au départ, oui quand la dernière étiquette ressemble à `v1.2.3` |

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

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `auto` | `false` | `true` : la relecture automatique, dès qu'un agent a fini un travail, sur votre quota. `false` : un travail n'est relu que quand vous tapez `r` |
| `enabled` | `true` | `false` : aucune relecture, même avec `r` |
| `timeout` | `300` | Le temps que peut prendre un relecteur, en secondes |
| `concurrency` | `1` | Le nombre de relectures en même temps |
| `explain` | `"on_a_key"` | Quand l'explication d'un travail fini est écrite sans que vous la demandiez : `"on_a_key"` (jamais), `"several_parts"` (quand le travail touche plusieurs parties) ou `"always"` (toujours). La ligne *explanation of a change* des réglages dit ce que dépense chaque valeur |

Le modèle et le nombre de relecteurs sont dans les [règles](rules.md#review). Un relecteur lit vite et donne au plus
six remarques. Un deuxième relecteur, qu'un changement à haut risque a au départ, lit à fond et en donne au plus
douze.

#### La relecture par IA

[À quoi elle sert, quand elle démarre et où sont ses remarques](../guides/ai-review.md).

La relecture est une session de Claude Code que volee lance dans la copie de l'agent, sur votre compte Claude, avec
sa propre demande. Elle ne peut que lire :

- trois outils, `Read`, `Grep` et `Glob` ;
- pas de shell, aucun outil qui écrit, aucun outil réseau, aucun outil d'un serveur MCP ;
- aucun hook, et un plafond sur son coût.

volee lit lui-même les commits et le diff et les donne à la session comme des données. Sans shell, la session ne peut
pas lancer vos tests ni lire plus d'historique que les commits du changement.

Ce n'est plus `/code-review` de Claude Code, que vous pouvez toujours lancer vous-même dans une session à vous. Avant
la 0.34.0, la session de relecture avait un shell limité aux commandes git et lisait les réglages de la copie :
[passez à la 0.34.0 si vous utilisez la relecture par IA](../start/security.md#de-la-0190-à-la-0330-mettez-à-jour-si-vous-utilisez-la-relecture-par-ia).

Que la session ne puisse pas lire hors de la copie qu'elle relit est mesuré sur Claude Code 2.1.358, et aucune option
de Claude Code ne le promet. Les serveurs MCP de votre compte sont listés à la session, et n'ont pas été appelés en
deux essais.

#### L'explication d'un changement

La même session peut expliquer un changement avant que vous lisiez son diff : ce qui change, pourquoi, cinq endroits
au plus à regarder d'abord, ce qui n'y est pas et, quand cela aide, un parcours dans le code. Vous la demandez [dans
la fenêtre de relecture](../guides/read-and-merge.md#demander-à-une-ia-de-lexpliquer-ou-de-le-lire-aussi), ou avec
[`volee review <agent> --explain`](commands.md#lire-un-changement).

- **Son coût est dit avant.** Les secondes d'abord, puis les tokens, qui comptent dans votre quota. L'équivalent en
  argent n'est jamais une facture. Après, elle dit ce qu'elle a vraiment coûté et quel modèle a répondu.
- **Elle est gardée pour le commit.** La redemander pour le même commit ne lance aucune demande. Après un commit de plus, elle
  est encore affichée, avec la mention qu'elle date de l'ancien commit.
- **volee vérifie ce qu'il peut.** Chaque endroit doit exister à ce commit, et chaque lien du parcours doit avoir son
  nom sur cette ligne précise. Un lien introuvable est gardé, marqué et compté, comme dans `4 of 5 links found`. Le
  reste est l'avis d'un modèle, et c'est dit.
- **Dans votre langue.** Elle est écrite dans [la langue de l'IA](#ai), les noms du code laissés tels quels. Quand
  la réponse est revenue dans une autre langue, elle le dit : vos propres consignes Claude Code peuvent l'emporter
  sur la demande de volee.
- **Vous seul demandez**, ou `review.explain` si vous l'avez réglé ainsi, et vous seul arrêtez une écriture. Un
  agent peut lire ce qui est écrit.
- **Pas au-dessus de 250 Ko de diff.** Rien n'est alors demandé, et volee le dit.

Deux limites connues de la 0.34.0 : en français, une ligne d'une explication peut commencer par `:`, et les noms du
code gardent leurs accents graves dans le texte qu'une session a écrit.

#### Ce que la session lit de votre projet

La session charge vos propres réglages et consignes Claude Code, et aucun fichier de réglages de la copie : l'agent
dont le travail est lu aurait pu l'écrire. volee lui donne lui-même les consignes du projet, prises à la base du
changement : `CLAUDE.md` et `AGENTS.md` de la racine, et les fichiers qu'ils nomment avec `@` dans le projet (un
niveau, vingt fichiers, 60 Ko en tout). Elle ne reçoit pas le `CLAUDE.md` d'un sous-dossier, ni `.claude/rules`, ni
une règle que le changement lui-même ajoute.

### ai

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `language` | une supposition | La langue dans laquelle vous écrit toute IA que volee lance ou interroge, telle que vous la nommez : `"français"`, `"Deutsch"`, `"pt-BR"`. Une ligne, 40 caractères au plus |

```lua
ai = { language = "français" }
```

Sans choix et sans cette ligne, volee lit le réglage `language` de Claude Code, où il n'écrit jamais, et s'il n'y a
rien, c'est l'anglais. La ligne vaut jusqu'à ce que vous choisissiez dans volee ou avec `volee language` ;
`volee language --guess` y revient. volee lui-même reste en anglais.

### practice

Ce que volee fait de lui-même parmi les [bonnes pratiques](../guides/good-practice.md) : une position, parmi trois.

| Position | Ce que fait volee |
| --- | --- |
| `"look_after"` | Ce qui ne vous coûte rien, dit dans le Journal avec la façon de l'annuler. Ce qui a un coût reste seulement proposé |
| `"propose"` | Rien de lui-même : il conseille à un moment calme, et une touche le fait |
| `"never"` | Rien n'est fait, rien n'est dit |

```lua
practice = {
  position = "propose",                    -- for everything
  apart = { quiet_reports = "never" },     -- one practice, by its name
  projects = {
    docs = "look_after",                   -- a project, by its name in volee
    api = { position = "never", apart = { auto_merge = "look_after" } },
  },
  missions = { ["big-move"] = "never" },   -- a mission, by its name
}
```

`practice = "propose"` seul est la position pour tout. Le plus précis l'emporte : une mission, puis son projet, puis
tout. Une pratique mise à part par son nom l'emporte sur la position d'une portée, même plus précise. Entre deux qui
la nomment, la plus précise l'emporte.

Les noms sont `heavy_session`, `model_by_task`, `quiet_reports`, `agents_at_once`, `coordinator_worth`,
`auto_merge`, `old_guessed_waits`, `close_finished`, `stuck_agent`, `share_machine`, `quota_stop` et
`hand_over`. [Ce que fait chacune](../guides/good-practice.md#les-pratiques). `same_file` protège le travail : aucune position ne
la désactive.

- **Vous seul le changez**, dans volee ou avec `volee practice` : aucun agent ne le peut. Ce que vous y choisissez va
  dans `settings.json` et l'emporte sur cette ligne, et `r` y revient.
- **Certaines choses ne sont jamais faites sous une position générale.** `close_finished`, `stuck_agent`,
  `share_machine` et `auto_merge` n'agissent d'eux-mêmes que là où ils sont mis à part par leur nom. `auto_merge`
  agit aussi dans un projet que liste `auto_merge_repos` de vos [règles](rules.md), jusqu'à ce que vous choisissiez
  quelque chose pour lui dans ce projet.
- **Certaines sont seulement proposées dans la 0.34.0, quel que soit votre choix.** Une conversation neuve pour un
  lead devenu lourd (`heavy_session`) et un [coordinateur](../guides/roles.md) pour une mission qui grandit (`coordinator_worth`) attendent
  votre accord. `hand_over` ne fait rien, sauf par votre commande, `volee mission handover`.
- **`quiet_reports` vaut aussi pour une action terminée** pendant qu'une autre de la mission continue, quand elle ne
  laisse à l'agent du dessus [rien à décider](../guides/good-practice.md#un-compte-rendu-qui-ne-demande-rien).
- **`heavy_session` vaut aussi pour un [worker devenu lourd](../guides/good-practice.md#un-worker-devenu-lourd).** Son
  action suivante va à un agent neuf, et sans action suivante il est libéré : c'est fait sous `look_after`, avec votre
  accord sous `propose`. Sans agent au-dessus de lui, il n'est libéré qu'avec votre accord.
- **Quel que soit votre choix**, volee ne supprime jamais un travail, ne fusionne jamais sur des vérifications qui
  échouent, tournent encore ou sont illisibles, et ne publie jamais sans votre accord.
- **Une pratique ajoutée par une version ultérieure** est proposée, pas faite, à quelqu'un qui a répondu dans volee
  avant qu'elle existe. Une position écrite ici couvre ce qui vient plus tard.

### share

Lu seulement là où la pratique `share_machine` retient quelque chose. volee compte les suites de tests entières que
les hooks de vos agents disent en cours. Il en tourne au moins autant : un script qui en enveloppe un autre, une
commande en arrière-plan ou un autre terminal ne sont pas comptés. À partir de deux, la ligne du haut dit combien.

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `at_once` | `2` | À partir de combien de suites de tests entières vues en même temps l'action suivante d'une mission attend. `0` ne retient rien |
| `first` | `"nobody"` | Qui passe en premier quand une suite finit. `"nobody"` : toutes les actions retenues repartent ensemble. `"by_hand"` : aucune ne repart seule, vous dites laquelle avec `U`. `"nearest"` : la mission à qui il reste le moins d'actions, puis une de plus par minute |

Les deux sont relus quand vous enregistrez le fichier. Seule l'action suivante d'une mission attend, là où un agent
est au repos : aucune commande n'est retardée, refusée ou arrêtée. Une attente dure 15 minutes au plus, finit
d'elle-même quand une suite finit, quand les suites ne peuvent pas être comptées et quand le daemon est relancé, et `U`
la laisse partir. Une action que vous avez lancée vous-même n'est jamais retenue.

### limit

La [limite de votre abonnement](../guides/good-practice.md#la-limite-de-votre-abonnement), pour la pratique
`quota_stop`.

| Nom | Au départ | Ce que c'est |
| --- | --- | --- |
| `read` | `true` | Les agents que volee démarre ont une ligne d'état qui lit la part utilisée, et exécute la vôtre. `false` : ils n'en ont pas, et la limite est inconnue |
| `near` | `80` | À partir de quelle part la limite est proche, en pourcentage, sur les 5 heures ou sur la semaine |

`near` est relu quand vous enregistrez le fichier. `read` vaut pour les agents démarrés ensuite. Un agent garde la
ligne d'état que vous aviez quand il a été démarré.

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
| `hard` | `"fable"` ou celui de `best` : voir plus bas | Le modèle du travail difficile |
| `best` | `"opus"` | Le modèle du travail ordinaire : écrire du code, relire, et tout ce dont volee n'est pas sûr |
| `reads` | `"sonnet"` | Le modèle du travail léger qui ne fait que lire, lister ou vérifier |
| `light` | `"haiku"` | Le modèle du travail léger qui range ou prépare |

volee choisit entre eux [quand vous n'en nommez pas](commands.md#le-modèle-que-volee-choisit). La relecture d'un
travail fini a [son propre modèle](rules.md#review).

**Ce que vaut `hard` au départ.** Si vous commencez avec cette version, c'est `"fable"`, dès que vous répondez à la
question des [bonnes pratiques](../guides/good-practice.md) dans le démarrage guidé. Si vous aviez déjà volee, il reste
le modèle de `best` tant que vous n'écrivez pas la ligne vous-même : une mise à jour ne fait jamais passer votre travail
difficile à un modèle plus cher.

**Votre compte n'a peut-être pas ce modèle.** volee ne peut pas le savoir avant de lancer un agent. Il demande donc à
Claude Code de continuer dans ce cas avec le modèle de `best`, et le dit au lancement. Avec certains abonnements, Fable se
[paie aussi en crédits d'utilisation](https://code.claude.com/docs/en/model-config) : écrivez `hard = "opus"` si vous n'en
voulez pas.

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
texte des anciens appels d'outils et des messages entre agents s'efface.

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
| `settings.json` | Ce que vous avez choisi avec `,`, bonnes pratiques comprises | volee |
| `tui.json` | Le thème et les oiseaux | volee |
| `sound.json` | Les sons | volee |
| `repos.json` | Les projets que vous avez ajoutés | volee |
| `instructions/` | [Vos propres consignes](commands.md#vos-propres-consignes) par rôle | Vous |

Dans la fenêtre des thèmes, `b` change `background`, dans `tui.json` : `"terminal"` ou `"theme"`. `birds` garde le
plumage et la façon de dessiner les oiseaux, et `birds_after` le délai que vous avez choisi. volee garde ce que le
fichier contient d'autre.

Ce que vous avez choisi par-dessus une ligne de `config.lua` est deux fois dans ces fichiers, la deuxième sous
`over_config_lua`. Sans cela, comme pour un choix fait avant la 0.31.0, la ligne du fichier l'emporte. Pour les sons,
ce que vous avez choisi l'emporte réglage par réglage, et `config.lua` tient le reste. Le programme qui joue le son
n'est que dans `config.lua`.

`sides.json`, dans le dossier où volee garde ce dont il se souvient ([`VOLEE_STATE_DIR`](environment.md)), contient le
côté de l'arbre de chaque mission, pour que personne ne bouge d'un lancement au suivant. `sides.lock`, à côté, est
tenu par la fenêtre qui écrit. Les perdre ne coûte que les côtés. `view.json`, dans le même dossier, garde l'arbre ou
la liste, à quelle distance l'arbre est vu, l'ordre de la liste et ce qui y est replié.

Si volee ne peut pas lire un de ses fichiers, il le dit, le laisse tel quel et choisit la prudence : aucun son, pas de
relecture automatique (sauf s'il se souvient que vous l'avez choisie), et le lead ne répond pas pour vous.
