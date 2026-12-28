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
| `◉` rouge | *waits for you* (vous attend) | Il a dit que seul votre mot lui permet de continuer, ou autre chose vous attend dans son terminal |
| `◉` rouge | *seems to wait* (semble attendre) | Il s'est arrêté sur des mots qui semblent vous attendre. [C'est une supposition](../guides/answer-an-agent.md) |
| `◉` jaune | *asked*, et un nom | Il a demandé à l'agent au-dessus de lui. Après cinq minutes sans réponse, c'est pour vous |
| `◉` rouge | *1 waits*, *2 wait* (1 attend, 2 attendent) | Il est au repos, et des agents sous ses ordres vous attendent |
| `✗` rouge | *failed* (échec) | Il s'est arrêté sur une erreur, comme la limite de votre quota. Il a besoin de vous |
| `●` | *working* | Il est au travail |
| `✓` | *finished* (fini) | Il s'est arrêté, et a laissé des commits à lire |
| `✓` | *to read* (à lire) | Il a dit ce qu'a donné sa tâche, et vous ne l'avez pas lu |
| `✓` | *merged* (fusionné) | Il est au repos, et son travail est fusionné |
| `○` | *idle* (au repos) | Il est là, sans rien à faire |
| `◌` | *ended* (terminé) | Sa session est finie. `.` montre ou cache ceux-là |

Dans la liste de gauche, il n'y a que `◉`, `●`, et `○` pour tout le reste : le mot les distingue.

Un `◐` jaune à côté de l'état : il aimerait [votre avis](../guides/answer-an-agent.md#donner-votre-avis), et continue. Un
`✉` : un message pour lui n'est pas encore arrivé, et en rouge, un message n'a pas pu lui être remis.

*to close* (à clore) dit que sa mission est finie : [rangez-la](../guides/tidy-up.md#clore-une-mission) quand vous voulez.

Pendant que volee [prépare sa copie](../guides/give-work.md#savoir-où-il-travaille), un agent n'a pas démarré :

| Mot | Ce qu'il veut dire |
| --- | --- |
| *preparing* (en préparation) | Les paquets s'installent |
| *needs your yes* (il faut votre oui) | Ce qui serait lancé a changé, ou n'a jamais été accepté. `↵` le montre |
| *did not start* (n'a pas démarré) | Une commande a échoué. `↵` montre pourquoi, et ce que vous pouvez faire |

## Ce qu'un agent a lancé

C'est sous l'agent, sur sa carte.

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
| *no commit* (aucun commit) | Il n'a encore rien enregistré |
| *merged → main* (fusionné dans main) | Son travail est dans cette branche |
| *delivered, can end* (livré, peut finir) | Tout ce qu'il a fait est dans la branche de sa mission |

## Qui l'a fait, dans le Journal

`J` liste ce qui a été décidé et fait. Une colonne dit par qui :

| Mot | Qui |
| --- | --- |
| *you* | Vous l'avez demandé |
| *lead* | Un lead l'a fait |
| *agent* | Un autre agent l'a fait |
| *auto* | volee l'a fait de lui-même, comme une fusion que [vos règles](../../reference/rules.md#merge-by-itself) permettent |
| Rien | Un réglage a été changé : la ligne dit d'où |

Sur un écran étroit, `↵` ouvre la ligne, qui le dit aussi.

Les signes d'une étape sont dans [Mener une mission](../guides/run-a-mission.md#voir-où-elle-en-est).
