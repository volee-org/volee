---
title: Les signes et les mots
description: Ce que chaque signe et chaque mot de l'écran de volee dit d'un agent, de ses assistants et de son travail.
---

Vous voyez un signe ou un mot à côté d'un agent, et vous vous demandez ce qu'il veut dire. Cherchez-le ici.

## L'état d'un agent

| Signe | Mot | Ce qu'il veut dire |
| --- | --- | --- |
| `◉` rouge | *permission* | Il demande à lancer quelque chose : vous autorisez ou vous refusez |
| `◉` rouge | *question* | Il vous a demandé quelque chose |
| `◉` rouge | *waits for you* (vous attend) | Il a dit qu'il ne peut pas continuer sans vous, ou autre chose vous attend dans son terminal |
| `◉` rouge | *seems to wait* (semble attendre) | Il a fini son tour par des mots qui semblent vous attendre. [C'est une supposition](../guides/answer-an-agent.md) |
| `◉` jaune | *asked*, et un nom | Il a posé une question à l'agent qui le dirige. Après cinq minutes sans réponse, c'est à vous de répondre |
| `◉` rouge | *1 waits*, *2 wait* (1 attend, 2 attendent) | Il est au repos, et des agents sous ses ordres vous attendent |
| `✗` rouge | *failed* (échec) | Une erreur a interrompu son tour, par exemple la limite de votre quota. Il a besoin de vous |
| `●` | *working* | Il est au travail |
| `✓` | *finished* (fini) | Il a fini son tour et laissé des commits à lire |
| `✓` | *to read* (à lire) | Il a donné le résultat de sa tâche, et vous ne l'avez pas lu |
| `✓` | *merged* (fusionné) | Il est au repos, et son travail est fusionné |
| `○` | *idle* (au repos) | Il est là, sans rien à faire |
| `◌` | *ended* (terminé) | Sa session est terminée. `.` montre ou cache ces agents-là |

Dans la liste de gauche, il n'y a que `◉`, `●` et, pour tout le reste, `○` : c'est le mot qui les distingue.

Un `◐` jaune à côté de l'état veut dire qu'il aimerait [votre avis](../guides/answer-an-agent.md#donner-votre-avis),
mais continue. Un `✉` veut dire qu'un message pour lui n'est pas encore arrivé ; en rouge, qu'un message n'a pas pu lui
être remis.

*to close* (à clore) dit que sa mission est finie : [rangez-la](../guides/tidy-up.md#clore-une-mission) quand vous voulez.

Pendant que volee [prépare sa copie](../guides/give-work.md#savoir-où-il-travaille), un agent n'a pas démarré :

| Mot | Ce qu'il veut dire |
| --- | --- |
| *preparing* (en préparation) | Les paquets s'installent |
| *needs your yes* (il faut votre accord) | Les commandes que vous aviez acceptées ont changé depuis. L'agent attend votre nouvel accord. `↵` montre ce qui a changé |
| *did not start* (n'a pas démarré) | Une commande a échoué. `↵` montre pourquoi, et ce que vous pouvez faire |

## Ce qu'un agent a lancé

Ces signes sont sous l'agent, sur sa carte.

| Signe | Ce que c'est |
| --- | --- |
| `◇` | Un assistant : un agent à l'intérieur de sa propre session |
| `▷` | Une commande qu'il lance en arrière-plan |
| `◎` | Quelque chose qu'il surveille |
| `▫` | Un programme qu'il a lancé et laissé tourner |

Ce qui a échoué porte un `✗`.

## Son travail

| Mot | Ce qu'il veut dire |
| --- | --- |
| *+212 −18 ↑3* | Les lignes ajoutées, les lignes retirées, et 3 commits que la branche de base n'a pas |
| *dirty*, *not committed* (pas dans un commit) | Il a des changements qu'aucun commit ne contient |
| *no commit* (aucun commit) | Il n'a encore fait aucun commit |
| *merged → main* (fusionné dans main) | Son travail est dans cette branche |
| *delivered, can end* (livré, on peut y mettre fin) | Tout ce qu'il a fait est dans la branche de sa mission |

## Qui l'a fait, dans le Journal

`J` liste ce qui a été décidé et fait. Une colonne dit par qui :

| Mot | Qui |
| --- | --- |
| *you* | Vous l'avez demandé |
| *lead* | Un lead l'a fait |
| *agent* | Un autre agent l'a fait |
| *auto* | volee l'a fait de lui-même, comme une fusion que [vos règles](rules.md#fusionner-tout-seul) permettent |
| Rien | Un réglage a été changé : la ligne dit d'où |

Sur un écran étroit, `↵` ouvre la ligne, qui le dit aussi.

Les signes des actions d'une mission sont dans [Mener une mission](../guides/run-a-mission.md#voir-où-elle-en-est).
