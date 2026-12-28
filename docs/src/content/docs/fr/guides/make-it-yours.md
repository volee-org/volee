---
title: Le régler à votre goût
description: Choisir à quoi volee ressemble, et quand il vous appelle.
---

**Essayez sans risque.** `volee demo` ouvre les mêmes réglages et ne garde rien.

## Changer un réglage

1. Tapez `,` depuis n'importe quel écran.
2. `↑` `↓` choisissent une ligne, `←` `→` la changent. Le changement compte tout de suite.
3. `esc` ferme.

Ce que fait une ligne est écrit à côté, avec sa valeur de départ. `r` revient à cette valeur.

<!-- PICTURE: the window of the settings.
     Recorded screen: settings__tests__settings_sound_120x40. -->

## Choisir quand il vous appelle

Au départ, **seule une question fait entendre un son** : un premier, et un autre au bout d'une demi-heure si
elle attend toujours.

| Vous aimeriez | La ligne à changer |
| --- | --- |
| Aucun son | *sounds* (les sons) |
| Un son pour une autorisation aussi, ou pour un travail fini | *a permission*, *finished work*. `p` joue le son |
| Un son plus doux | *volume*, ou un autre son pour *a question* |
| Le silence la nuit | *quiet hours* (heures de silence). Ce qui attend reste à l'écran, et sonne une fois quand elles se terminent |
| Pas de deuxième appel | *remind me after* (me le rappeler après) |
| Aucun message de votre ordinateur | *system notification* (notification du système) |

Avec *system notification* sur *when unseen* (quand vous ne regardez pas), votre ordinateur ne montre un
message que si volee n'est pas devant vous.

Les sons et les messages arrivent, que volee soit ouvert à l'écran ou non.

## Choisir les couleurs

`espace`, `u`, `t` montre les thèmes, chacun sur tout l'écran à mesure que vous avancez. `↵` en garde un,
`esc` revient en arrière.

Au départ, volee suit votre terminal, clair ou sombre, et garde son fond. `b` peint le fond du thème à la
place.

## Faire connaissance avec les oiseaux

`b` montre vos agents en oiseaux, la nuit, dans un chêne. L'un tisse son nid : il travaille. Un autre devient
rouge et appelle : il vous attend. `esc` revient.

- Ils viennent d'eux-mêmes après cinq minutes sans une touche. N'importe quelle touche ramène votre écran, et
  ne fait rien d'autre.
- `r` rejoue, en une demi-minute, ce qui s'est passé depuis que vous avez fermé volee.
- `f` change leurs plumes.

Pour choisir quand ils viennent, ou jamais : `espace`, `u`, `b`. Pour arrêter tout ce qui bouge :
*animations*, dans les réglages.

<!-- PICTURE: the oak with its birds, or the bird animation of the site.
     Recorded screen: aviary__tests__missions_100x30. -->

## Décider qui fait quoi sans vous

Ces lignes changent plus que l'apparence, sous **who decides** (qui décide) :

| Ligne | Au départ | Ce qu'elle fait |
| --- | --- | --- |
| *the lead answers for me* (le lead répond pour moi) | désactivé | [Son oui vaut alors le vôtre](work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous) |
| *automatic review* (relecture automatique) | activé | Une deuxième IA lit chaque travail fini, sur votre quota. Désactivé, vous le demandez avec `r` |
| *reports* (comptes rendus) | réveille | Un lead est réveillé quand un agent sous ses ordres s'arrête |

**Aucun agent ne peut les changer par volee.** Un agent qui peut lancer n'importe quelle commande pourrait
quand même modifier le fichier plus bas : volee montre, sur la ligne du haut, quand le lead répond pour vous.

## Changer la façon de travailler de vos agents

- **Pour une seule tâche**, dites-le dans votre demande : « un agent à la fois », « des petits commits ». Ceux
  qui distribuent le travail ont pour consigne de faire passer votre façon de travailler en premier, et de la
  transmettre.
- **Pour un projet**, écrivez-le là où votre agent lit déjà ses instructions, et faites un commit du fichier.
  Pour Claude Code, c'est `CLAUDE.md`. Un agent part de ce qui est dans un commit.
- **Son modèle et son niveau d'effort** sont dans la fenêtre qui le lance. Pour un agent déjà là :
  sélectionnez-le, puis `,` et `tab`. [Ce que le changement lui
  fait](give-work.md#changer-son-modèle-ou-ce-quil-peut-faire)

<details><summary>Lire ce que volee dit à un agent</summary>

Pour chaque agent qu'il lance, volee écrit d'abord les consignes dans un fichier texte :

```text
~/.local/state/volee/daemon/briefs/<name>-<id>.md
```

Il y a son rôle, qui est au-dessus de lui, où demander, ce qu'il ne doit pas faire, et les commandes qu'il peut
utiliser. Aucun réglage ne change ce texte. Un agent que vous avez ouvert vous-même n'a pas ce fichier.

</details>

<details><summary>Écrire vos réglages dans un fichier</summary>

`~/.config/volee/config.lua` contient les mêmes réglages, et d'autres. `volee config init` écrit un exemple
commenté, et `volee config check` dit s'il est juste.

**Ce que dit ce fichier l'emporte.** La fenêtre montre alors `config.lua` à côté de la ligne, et `e` l'ouvre à cet
endroit. [Tous les réglages](../../reference/settings.md).

</details>

<details><summary>Les oiseaux s'affichent mal</summary>

Il leur faut un terminal en vraies couleurs (*true color*), d'au moins 80 colonnes et 24 lignes. Sans cela, volee
les montre comme une liste, avec des mots. Si vous voyez des carrés vides, tapez `x` jusqu'à ce que le dessin soit
bon.

</details>

## Ensuite

Vous savez faire tout ce à quoi sert volee. Gardez [Quand ça ne va pas](troubleshooting.md) pour le jour où vous en
aurez besoin.
