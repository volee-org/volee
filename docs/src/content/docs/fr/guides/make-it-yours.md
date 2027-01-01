---
title: Régler volee à votre goût
description: Choisir l'apparence de volee, et quand il vous appelle.
---

**Essayez sans risque.** `volee demo` ouvre les mêmes réglages et ne garde rien.

## Changer un réglage

1. Tapez `,` depuis n'importe quel écran.
2. Choisissez une ligne avec `↑` `↓` et changez-la avec `←` `→`. Le changement prend effet immédiatement.
3. Fermez avec `esc`.

<!-- re-read with the next release: on a line chosen over config.lua, r goes back to config.lua ("r config.lua").
Elsewhere the key stays "r default". -->

La fenêtre dit ce que fait la ligne choisie. `r` revient à sa valeur de départ.

![Les réglages s'ouvrent. La sélection descend jusqu'au son d'une question, que la flèche droite fait passer de Glass à Hero. Puis la fenêtre se ferme.](../../../../../public/films/settings.webp)
*Le changement se fait aussitôt : il n'y a rien à enregistrer.*

## Choisir quand il vous appelle

Au départ, **seules les questions sonnent** : une première fois, puis une seconde au bout d'une demi-heure si
vous n'avez pas répondu. Une question à laquelle vous répondez aussitôt ne sonne pas.

| Pour | La ligne à changer |
| --- | --- |
| N'avoir aucun son | *sounds* (les sons) |
| Avoir aussi un son pour une demande d'autorisation, ou pour un travail fini | *a permission*, *finished work*. `p` joue le son |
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

<!-- re-read with the next release: For the birds and their delay, the window will say "…: what you keep here wins
over it." -->

Pour choisir quand ils viennent, ou ne plus les voir : `espace`, `u`, `b`. Pour arrêter tout ce qui bouge :
*animations*, dans les réglages.

![volee demo, vu en oiseaux. Un grand chêne la nuit, sous la lune. Le lead est en haut du tronc, les autres le long des branches. Deux oiseaux rose vif battent des ailes, et une bulle dit tour à tour ce que chacun demande. D'autres tissent ou dorment.](../../../../../public/films/birds.webp)
*Les deux oiseaux roses vous attendent, et la bulle dit ce que chacun demande.*

## Décider qui fait quoi sans vous

<!-- re-read with the next release: the automatic review is off until you choose it on a new installation, and an installation that already runs keeps it on. -->

Ces lignes, sous **who decides** (qui décide), changent plus que l'apparence :

| Ligne | Au départ | Ce qu'elle fait |
| --- | --- | --- |
| *the lead answers for me* (le lead répond pour moi) | désactivé | [Son oui vaut alors le vôtre](work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous) |
| *automatic review* (relecture automatique) | désactivé si vous ne l'avez pas coché au premier démarrage, activé si vous avez sauté cet écran | Une deuxième IA lit chaque travail fini, sur votre quota. Si vous la désactivez, vous la demandez avec `r` |
| *reports* (comptes rendus) | *wake* (réveiller) | Un lead est réveillé quand un de ses agents finit, échoue ou l'interroge. *wait* : il l'apprend à son prochain tour. *none* : jamais |

<!-- re-read with the next release: The top line will say "the lead answers for you (in config.lua: , changes it)".
-->

**Aucun agent ne peut les changer en passant par volee.** Un agent qui peut lancer n'importe quelle commande
pourrait quand même modifier le fichier de réglages. C'est pourquoi la ligne du haut signale toujours quand le lead
répond pour vous.

## Changer la façon de travailler de vos agents

- **Pour une seule tâche**, dites-le dans votre demande : « un agent à la fois », « des petits commits ». volee
  demande à ceux qui distribuent le travail de suivre d'abord vos habitudes et de les transmettre.
- **Pour un projet**, écrivez-le là où votre agent lit déjà ses instructions, et faites un commit du fichier.
  Pour Claude Code, c'est `CLAUDE.md`. Sans commit, un nouvel agent ne le verra pas.
- **Son modèle et son niveau d'effort** se choisissent dans la fenêtre qui le lance. Pour un agent déjà là,
  sélectionnez-le, puis tapez `,` et `tab`. [Ce que ce changement
  implique](give-work.md#changer-son-modèle-ou-ce-quil-peut-faire)

<details><summary>Lire ce que volee dit à un agent</summary>

Pour chaque agent qu'il lance, volee écrit d'abord les consignes dans un fichier texte :

```text
~/.local/state/volee/daemon/briefs/<name>-<id>.md
```

Ce fichier contient son rôle, le nom de l'agent qui le dirige, à qui poser ses questions, ce qu'il ne doit pas
faire et les commandes qu'il peut utiliser. Aucun réglage ne change ce texte. Un agent que vous avez ouvert
vous-même n'a pas ce fichier.

</details>

<details><summary>Écrire vos réglages dans un fichier</summary>

`~/.config/volee/config.lua` contient les mêmes réglages, et d'autres. `volee config init` écrit un exemple
commenté, et `volee config check` vérifie qu'il est valide.

<!-- re-read with the next release: config.lua no longer wins. What you choose in volee wins over it, both are shown,
r goes back to the file, and volee never writes that file. A line held by config.lua will say "Written in config.lua.
What you choose here wins over it:", with the keys "←→ change   e open it". A line chosen over it will say "Chosen in
volee; config.lua says "on": r to go back to it.", with "←→ change   r config.lua   e open it". Elsewhere the key
stays "r default". -->

**Ce fichier l'emporte toujours.** La fenêtre affiche alors `config.lua` à côté de la ligne, et `e` l'ouvre à cet
endroit. [Tous les réglages](../reference/settings.md).

</details>

<details><summary>Les oiseaux s’affichent mal</summary>

Il leur faut un terminal en vraies couleurs (*true color*), d'au moins 80 colonnes et 24 lignes. Sinon, volee
les montre dans une liste, avec des mots. Si vous voyez des carrés vides, tapez `x` jusqu'à ce que le dessin soit
bon.

</details>

## Ensuite

Vous connaissez maintenant l'essentiel de volee. Gardez [Quand ça ne va pas](troubleshooting.md) pour le jour où
vous en aurez besoin.
