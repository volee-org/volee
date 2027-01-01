---
title: Régler volee à votre goût
description: Choisir l'apparence de volee, et quand il vous appelle.
---

**Essayez sans risque.** `volee demo` ouvre les mêmes réglages et ne garde rien.

## Changer un réglage

1. Tapez `,` depuis n'importe quel écran.
2. Choisissez une ligne avec `↑` `↓` et changez-la avec `←` `→`. Le changement prend effet immédiatement.
3. Fermez avec `esc`.

La fenêtre dit ce que fait la ligne choisie, et d'où vient sa valeur. `r` revient à sa valeur de départ.

`tab` passe à une seconde page, [les bonnes pratiques](good-practice.md) : ce que volee peut faire de lui-même.
Les réglages d'un seul agent sont ailleurs : sélectionnez-le, puis tapez `S` (`maj` et `s`).

![Les réglages s'ouvrent. La sélection descend jusqu'au son d'une question, que la flèche droite fait passer de Glass à Hero. Puis la fenêtre se ferme.](../../../../../public/films/settings.webp)
*Le changement se fait aussitôt : il n'y a rien à enregistrer.*

## Choisir quand il vous appelle

Au départ, **seules les questions sonnent** : une première fois, puis une seconde au bout d'une demi-heure si
vous n'avez pas répondu. Une question à laquelle vous répondez aussitôt ne sonne pas.

| Pour | La ligne à changer |
| --- | --- |
| N'avoir aucun son | *sounds* (les sons) |
| Avoir aussi un son pour une demande d'autorisation, ou pour un travail fini | *a permission*, *work to review*. `p` joue le son |
| Un son plus doux | *volume*, ou un autre son pour *a question* |
| Le silence la nuit | *quiet hours* (heures de silence). Ce qui attend reste à l'écran, et un son vous le signale à la fin de ces heures |
| Ne pas être rappelé | *remind me after* (me le rappeler après) |
| Ne plus voir de message de votre ordinateur | *system notification* (notification du système) |

Avec *system notification* sur *when unseen* (quand vous ne regardez pas), votre ordinateur n'affiche un
message que si volee n'est pas sous vos yeux.

Les sons et les messages arrivent même quand l'écran de volee est fermé.

## Choisir les couleurs

`espace`, `u`, `t` ouvre la liste des thèmes. Chacun s'applique à tout l'écran quand vous passez dessus. `↵` le
garde, `esc` revient au précédent.

![La liste des thèmes s'ouvre. À chaque ligne, tout l'écran change de couleurs. Entrée garde le dernier.](../../../../../public/films/theme.webp)
*Tout l'écran montre chaque thème avant que vous en gardiez un.*

Au départ, volee suit les couleurs de votre terminal, clair ou sombre, et en garde le fond. `b` met le fond du
thème à la place.

## Faire connaissance avec les oiseaux

`b` montre vos agents en oiseaux, la nuit, dans un chêne. L'un tisse son nid : il travaille. Un autre devient
rose vif et appelle : il vous attend. [Tous les autres, état par état](birds.md#état-par-état). `esc` revient.

- Ils apparaissent tout seuls après cinq minutes sans une touche. N'importe quelle touche ramène votre écran et
  ne fait rien d'autre.
- `r` rejoue, en une demi-minute, ce qui s'est passé depuis que vous avez fermé volee.
- `f` change leurs plumes.

Pour choisir quand ils viennent, ou ne plus les voir : `espace`, `u`, `b`. Pour arrêter tout ce qui bouge :
*animations*, dans les réglages.

![volee demo, vu en oiseaux. Un grand chêne la nuit, sous la lune. Le lead est en haut du tronc, les autres le long des branches. Deux oiseaux rose vif battent des ailes, et une bulle dit tour à tour ce que chacun demande. D'autres tissent ou dorment.](../../../../../public/films/birds.webp)
*Les deux oiseaux roses vous attendent, et la bulle dit ce que chacun demande.*

## Décider qui fait quoi sans vous

Ces lignes, sous **who decides** (qui décide), changent plus que l'apparence :

| Ligne | Au départ | Ce qu'elle fait |
| --- | --- | --- |
| *the lead answers for me* (le lead répond pour moi) | désactivé | [Son oui vaut alors le vôtre](work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous) |
| *automatic review* (relecture automatique) | désactivé. Une installation qui le faisait déjà le garde activé | Une deuxième IA lit chaque travail fini, sur votre quota. Désactivé, vous la demandez avec `r` |
| *explanation of a change* (explication d'un changement) | *only on a key* (seulement sur une touche) | Une IA explique un travail fini, avec des schémas, sur votre quota : quand vous tapez `a`, *when several parts* (quand plusieurs parties sont touchées), ou *always* (toujours), d'avance. [Ce que cela coûte](read-and-merge.md) |
| *language of the AI* (langue de l'IA) | une supposition, tant que vous n'avez pas répondu au premier démarrage | La langue dans laquelle vous écrivent les agents que volee lance. La relecture et l'explication la suivent |
| *reports* (comptes rendus) | *wake* (réveiller) | Un lead est réveillé quand un de ses agents finit, échoue ou l'interroge. *wait* : il l'apprend à son prochain tour. *none* : jamais |

**Aucun agent ne peut les changer en passant par volee.** Un agent qui peut lancer n'importe quelle commande
pourrait quand même modifier le fichier de réglages. C'est pourquoi la ligne du haut signale toujours quand le lead
répond pour vous.

### La langue de l'IA

`↵` sur cette ligne vous laisse taper une langue, par son nom. `r` revient à la supposition, que volee tire du
réglage de langue de Claude Code, ou à défaut de l'anglais. `volee language` dit quelle est cette langue et
comment volee le sait.

Les écrans de volee restent en anglais. Dans une explication, les phrases que volee écrit lui-même sont dans
votre langue si c'est l'anglais ou le français, et en anglais pour toute autre. Les noms du code ne sont jamais
traduits.

Vos propres consignes pour Claude Code sont lues par toutes les sessions, et peuvent l'emporter sur ce réglage.
Quand une réponse revient dans une autre langue que celle demandée, volee le dit.

## Changer la façon de travailler de vos agents

- **Pour une seule tâche**, dites-le dans votre demande : « un agent à la fois », « des petits commits ». volee
  demande à ceux qui distribuent le travail de suivre d'abord vos habitudes et de les transmettre.
- **Pour un projet**, écrivez-le là où votre agent lit déjà ses instructions, et faites un commit du fichier.
  Pour Claude Code, c'est `CLAUDE.md`. Sans commit, un nouvel agent ne le verra pas.
- **Son modèle et son niveau d'effort** se choisissent dans la fenêtre qui le lance. Pour un agent déjà là,
  sélectionnez-le, puis tapez `S` (`maj` et `s`). [Ce que ce changement
  implique](give-work.md#changer-son-modèle-ou-ce-quil-peut-faire)
- **Pour tous les agents d'un rôle**, écrivez vos propres consignes : un fichier par [rôle](roles.md) (lead, coordinateur,
  worker, l'agent qui fait une partie du travail d'une mission) dans le dossier `instructions`, à côté de `config.lua`. Elles sont lues à chaque lancement et placées
  avant celles de volee, qui ne les réécrit jamais. `volee instructions` dit où sont les fichiers, et la dernière ligne des réglages aussi, *your instructions* (vos
  consignes) : `e` ouvre le fichier affiché. Un agent déjà lancé n'est prévenu de rien.

<details><summary>Lire ce que volee dit à un agent</summary>

Pour chaque agent qu'il lance, volee écrit d'abord les consignes dans un fichier texte :

```text
~/.local/state/volee/daemon/briefs/<name>-<id>.md
```

Ce fichier contient son rôle, le nom de l'agent qui le dirige, à qui poser ses questions, ce qu'il ne doit pas
faire et les commandes qu'il peut utiliser. Un agent que vous avez ouvert
vous-même n'a pas ce fichier.

Pour lire ce qu'un agent d'un rôle recevrait maintenant, vos consignes d'abord, puis celles de volee :

```sh
volee instructions show lead
```

</details>

<details><summary>Écrire vos réglages dans un fichier</summary>

`~/.config/volee/config.lua` contient les mêmes réglages, et d'autres. `volee config init` écrit un exemple
commenté, et `volee config check` vérifie qu'il est valide.

**Ce que vous choisissez dans volee l'emporte sur ce fichier**, et volee ne l'écrit jamais. La fenêtre montre les
deux : une ligne tenue par le fichier dit `config.lua`, et `e` l'ouvre à cet endroit. Sur une ligne que vous avez
choisie par-dessus, `r` revient au fichier. [Tous les réglages](../reference/settings.md).

Une seule ligne demande avant d'y revenir : *the lead answers for me* (le lead répond pour moi), quand le fichier
dit `on`.

</details>

<details><summary>Les oiseaux s’affichent mal</summary>

Il leur faut un terminal en vraies couleurs (*true color*), d'au moins 80 colonnes et 24 lignes. Sinon, volee
les montre dans une liste, avec des mots. Si vous voyez des carrés vides, tapez `x` jusqu'à ce que le dessin soit
bon.

</details>

## Ensuite

Vous connaissez maintenant l'essentiel de volee. Gardez [Quand ça ne va pas](troubleshooting.md) pour le jour où
vous en aurez besoin.
