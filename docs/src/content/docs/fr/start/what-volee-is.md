---
title: Ce qu'est volee
description: Ce que volee fait pour vos agents de code, ce qu'il laisse aux autres, et s'il est fait pour vous.
---

**volee est une tour de contrôle pour vos agents de code, dans votre terminal.** Il montre ce que
fait chacun, vous laisse ouvrir n'importe lequel pour lui parler, réunit au même endroit ce qui vous
attend, et vous aide à lire le travail avant de l'accepter.

L'agent qu'il prend en charge aujourd'hui est Claude Code. L'interface de volee est en anglais : cette
documentation garde ses mots tels qu'à l'écran, et les explique.

## Le problème

Un agent, c'est facile à suivre. Avec quatre, l'un attend un oui depuis dix minutes, un autre a fini
sans rien dire, et vous ne savez plus dans quel terminal il était. Les agents vont vite. Ce qui
manque, c'est votre attention.

## Ce qu'il fait

- **Il montre qui est là.** Vos agents, ce que fait chacun, et pour qui il travaille. Vous n'êtes pas
  obligé de les lancer avec volee.
- **Il les ouvre.** Vous parlez à un agent quand vous voulez, qu'il vous ait demandé quelque chose ou
  non, sans chercher son terminal. Si vous l'avez lancé vous-même dans un terminal ordinaire, il faut
  d'abord [une étape](../../reference/agents.md#the-background).
- **Il réunit ce qui vous attend.** Une autorisation, une question, un travail fini : vous voyez
  ensemble ce que vos agents attendent de vous, et rien ne se perd. Vous pouvez répondre de là, ou
  dans la conversation de l'agent. Celui qui voudrait seulement votre avis continue pendant que vous
  réfléchissez.
- **Il prépare la lecture.** Quand un agent a fini : ce qu'il dit avoir fait, ce que git dit qu'il a
  changé, le risque estimé par des règles simples (la taille, les fichiers touchés), et ce qu'il
  laisse ouvert.
- **Il prend le travail quand vous le dites.** Vous fusionnez exactement le commit que vous avez lu.
  Si la branche a bougé depuis, volee refuse.
- **Il distribue le travail, si vous voulez.** Un agent sur sa propre branche, ou une petite équipe
  menée par une session.

## Ce qu'il ne fait pas

- **Ce n'est pas une IA.** Les agents sont les vôtres, avec votre compte et vos réglages.
- **Ce n'est pas un bac à sable.** Ce qu'un agent peut faire dépend de ses propres autorisations.
  volee vous montre les demandes ; il ne construit pas de mur.
- **Il ne décide pas à votre place**, sauf si vous le dites : une règle peut fusionner un changement,
  et un agent que vous mettez à la tête des autres peut répondre à leurs questions. Sans réponse de
  votre part, volee n'autorise rien.
- **Ce n'est pas un multiplexeur**, un programme qui partage un terminal en plusieurs panneaux. Il
  marche dans un terminal ordinaire, et à côté de tmux et de quelques autres si vous en utilisez un.
- **Ce n'est pas un service.** Il n'y a pas de compte à ouvrir, ni de serveur à nous. De lui-même, il
  utilise un peu votre compte Claude : [ce qui sort de votre
  machine](security.md#ce-qui-sort-de-votre-machine).

## Est-ce pour vous ?

| Oui, si | Pas aujourd'hui, si |
| --- | --- |
| Vous avez souvent plus d'un agent au travail | Vous en utilisez un à la fois, et cela vous va |
| Vous travaillez sur macOS ou Linux, dans un terminal | Vous êtes sur Windows |
| Votre agent est Claude Code | Votre agent en est un autre : voir [Les agents](../../reference/agents.md) |
| Vous voulez lire avant de fusionner | Vous voulez des agents qui fusionnent sans vous : volee le peut, pour les changements que vos règles jugent peu risqués, mais il n'est pas fait pour cela |
| Vous acceptez un programme jeune, avant la 1.0 | Il vous faut une version qui promet de ne pas changer |

Votre agent s'accorde-t-il lui-même les autorisations, comme Claude Code dans son
[mode](../../reference/agents.md#permission-modes) `auto` ? Alors aucune demande n'arrive jusqu'à volee.
Les questions et les travaux finis, oui.

## Ensuite

[Comment ça marche](how-it-works.md) : cinq mots et un dessin. Ou allez droit aux
[Premiers pas](first-steps.md). Vous vous demandez ce qu'il fait à votre machine ?
[Est-ce sans danger ?](security.md)
