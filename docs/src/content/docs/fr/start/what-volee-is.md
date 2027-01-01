---
title: Ce qu'est volee
description: volee est un orchestrateur d'agents de code pour votre terminal. Ce qu'il fait, ce qu'il ne fait pas, et s'il est fait pour vous.
---

**volee est la tour de contrôle de vos agents de code** : un orchestrateur d'agents de code, dans votre
terminal. Il peut leur distribuer le travail. Il montre aussi qui a besoin de vous, réunit ce qui attend
votre réponse, et vérifie avant de fusionner un travail. Chaque agent que volee lance travaille dans sa propre
copie de votre projet, et vous pouvez l'ouvrir et lui parler quand vous voulez.

L'agent qu'il prend en charge aujourd'hui est Claude Code. L'interface de volee est en anglais : cette
documentation garde les mots de l'écran et les explique.

## Le problème

Un agent, c'est facile à suivre. Avec quatre, l'un attend un oui depuis dix minutes, un autre a fini
sans rien dire, et vous ne savez plus dans quel terminal il était. Les agents vont vite : c'est votre
attention qui ne suit plus.

## Ce qu'il fait

- **Il montre qui est là.** Vos agents, ce que fait chacun et pour qui il travaille. Vous n'êtes
  pas obligé de lancer vos agents avec volee.
- **Il les ouvre.** Vous parlez à un agent quand vous voulez, qu'il vous ait demandé quelque chose ou
  non, sans chercher son terminal. Si vous l'avez lancé vous-même dans un terminal ordinaire, il faut
  d'abord [une manipulation](../reference/agents.md#larrière-plan).
- **Il réunit ce qui vous attend.** Autorisations, questions, travaux finis : tout est dans une seule
  liste, et rien ne se perd. Vous répondez là, ou dans la conversation de l'agent. Un agent qui
  voudrait seulement votre avis continue pendant que vous réfléchissez.
- **Il prépare la lecture.** Quand un agent a fini, vous voyez ce qu'il dit avoir fait, ce qu'il a
  vraiment changé d'après git, le risque estimé par des règles simples (la taille, les fichiers
  touchés) et ce qui reste à faire.
- **Il fusionne quand vous le décidez.** Vous fusionnez exactement le commit que vous avez lu. Si la
  branche a bougé depuis, volee refuse.
- **Il distribue le travail, si vous voulez.** À un agent sur sa propre branche, ou à une petite équipe
  menée par l'un d'eux. Rien de cela n'est obligatoire : [votre façon de
  travailler](../guides/your-way.md).

![Dans l'arbre, la sélection part d'un worker en rouge, qui attend une autorisation. Elle monte au coordinateur de sa mission, puis au lead, et redescend jusqu'au worker.](../../../../../public/films/tree.webp)
*Suivez la sélection : un worker, son coordinateur, puis le lead au-dessus d'eux.*

Lead, coordinateur, worker : chacun est un agent, la même session Claude Code. Seul son rôle change, c'est-à-dire
ce qui lui est demandé. Un **lead** est un agent qui parle avec vous et suit tout, un **coordinateur** un agent qui
mène une mission, un **worker** un agent qui fait une tâche dans un projet. [Qui est qui](../guides/roles.md)

## Ce qu'il ne fait pas

- **Ce n'est pas une IA.** Les agents sont les vôtres, avec votre compte et vos réglages.
- **Ce n'est pas un bac à sable.** Ce qu'un agent peut faire dépend de ses propres autorisations. volee
  vous montre ses demandes, il ne l'enferme pas.
- **Il ne décide pas à votre place**, sauf si vous le voulez : une règle peut fusionner un changement,
  et un agent que vous mettez à la tête des autres peut répondre à leurs questions. Tant que vous ne
  répondez pas, volee n'autorise rien.
- **Ce n'est pas un multiplexeur**, un programme qui partage un terminal en plusieurs panneaux. Il
  marche dans un terminal ordinaire, et avec tmux ou un outil semblable, si vous en utilisez un.
- **Ce n'est pas un service.** Vous n'avez pas de compte à ouvrir, et nous n'avons aucun serveur. De
  lui-même, il utilise un peu votre compte Claude : [ce qui sort de votre
  machine](security.md#ce-qui-sort-de-votre-machine).

## Est-ce pour vous ?

| Oui, si | Pas aujourd'hui, si |
| --- | --- |
| Vous avez souvent plusieurs agents au travail | Vous en utilisez un à la fois, et cela vous suffit |
| Vous travaillez sur macOS ou Linux, dans un terminal | Vous êtes sur Windows |
| Votre agent est Claude Code | Vous utilisez un autre agent : voir [Les agents](../reference/agents.md) |
| Vous voulez lire avant de fusionner | Vous voulez des agents qui fusionnent sans vous : volee peut le faire pour les changements que vos règles jugent peu risqués, mais il n'est pas fait pour cela |
| Un programme jeune, [en bêta](#volee-est-en-bêta), ne vous gêne pas | Il vous faut une version qui promet de ne pas changer |

Un autre outil vous conviendrait peut-être mieux : [Existe-t-il d'autres
outils ?](questions.md#existe-t-il-dautres-outils-)

Certains agents s'accordent eux-mêmes les autorisations, comme Claude Code dans son
[mode](../reference/agents.md#les-modes-dautorisation) `auto`. Leurs demandes n'arrivent alors pas
jusqu'à volee, mais vous y voyez toujours leurs questions et leurs travaux finis.

## volee est en bêta

volee sert pour de vrai tous les jours, mais rien n'est définitif.

- **Ce que cela veut dire.** Les écrans, les touches, les réglages et les commandes peuvent changer d'une version à la
  suivante. Il y a des défauts, et chaque version dit ses limites connues dans [Les nouveautés](../project/whats-new.md)
  et dans le [CHANGELOG](https://github.com/volee-org/volee/blob/main/CHANGELOG.md).
- **Ce qu'il faut faire.** Gardez votre travail dans git, lisez avant de fusionner, lisez le CHANGELOG avant une mise à
  jour, et [dites ce qui casse](https://github.com/volee-org/volee/issues).
- **Ce qui ne change pas.** Les promesses de sécurité : ce sont celles que dit [Est-ce sans danger ?](security.md), pas
  plus.

## Ensuite

[Comment ça marche](how-it-works.md) : cinq mots et quelques dessins. Ou commencez tout de suite, avec les
[Premiers pas](first-steps.md). Et si vous vous demandez ce que volee fait à votre machine :
[Est-ce sans danger ?](security.md)
