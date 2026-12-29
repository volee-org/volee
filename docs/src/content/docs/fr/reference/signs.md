---
title: Les signes et les mots
description: Ce que chaque signe et chaque mot de l'écran de volee dit d'un agent, de ses assistants et de son travail.
---

Vous voyez un signe ou un mot à côté d'un agent, et vous vous demandez ce qu'il veut dire. Cherchez-le ici.

## L'état d'un agent

<!-- re-read with the next release: the frame of a card says the state with a word or a sign, never with a colour
alone: red when the agent waits for you, yellow when it asks for an opinion, green when its work is finished. On a
narrow card, the word of an agent that waits for you comes before its name. A mission says "finished", in green, only
once nobody works there: before, "1 finished · 1 working", or "3 at work" when its coordinator ended its own turn. A
folded row of the list says what it hides: "+3" agents, "◉1" that waits, "◐1" that would like an opinion, "▷2" things
it runs. The list has no column for the role, and ◆ is before the name of a lead or a mission. Known limit: when a
coordinator has something to read while its agents work, the list says only "1 at work". -->

Un seul tableau pour les deux écrans : l'arbre de vos agents, et [les oiseaux](../guides/birds.md).

| Sur l'arbre | Ce que cela veut dire | Son oiseau | Vous |
| --- | --- | --- | --- |
| `◉` rouge, *permission* | Il demande à lancer quelque chose | ![](../../../../../public/birds/waiting.webp) [Rose vif, il appelle](../guides/birds.md#il-vous-attend) | [Autorisez ou refusez](../guides/answer-an-agent.md#autoriser-ou-refuser-une-commande) |
| `◉` rouge, *question* | Il vous a demandé quelque chose | Rose vif, il appelle | [Répondez](../guides/answer-an-agent.md#répondre-à-une-question) |
| `◉` rouge, *waits for you* (vous attend) | Il a dit qu'il ne peut pas continuer sans vous, ou autre chose vous attend dans son terminal | Rose vif, il appelle | Ouvrez sa conversation |
| `◉` rouge, *seems to wait* (semble attendre) | Il a fini son tour par des mots qui semblent vous attendre. [C'est une supposition](../guides/answer-an-agent.md) | Rose vif, il appelle | Regardez |
| `✗` rouge, *failed* (échec) | Une erreur a interrompu son tour, par exemple la limite de votre quota | ![](../../../../../public/birds/blocked.webp) [Plumes hérissées, un `!`](../guides/birds.md#il-est-bloqué) | Allez voir |
| `✓` vert, *finished* (fini) | Il a fini son tour et laissé des commits | ![](../../../../../public/birds/to-read.webp) [Fier, près d'un œuf](../guides/birds.md#son-travail-est-à-lire) | [Lisez son travail](../guides/read-and-merge.md) |
| `✓` vert, *to read* (à lire) | Il a donné le résultat de sa tâche, sans commit à lire | Il dort | Lisez sa réponse |
| `◉` jaune, *asked* (a demandé), et un nom | Il a posé une question à l'agent qui le dirige | Il dort | Rien. Après cinq minutes sans réponse, c'est à vous de répondre |
| `◉` rouge, *1 waits*, *2 wait* (1 attend, 2 attendent) | Il est au repos, et des agents sous ses ordres vous attendent | Il dort. Ceux qui attendent sont rose vif | Répondez-leur |
| `●` *working* | Il est au travail | ![](../../../../../public/birds/working.webp) [Il tisse son nid](../guides/birds.md#il-travaille) | Rien |
| `✓` gris, *merged* (fusionné) | Il est au repos, et son travail est fusionné | ![](../../../../../public/birds/merged.webp) [Fier, près d'une moitié de coquille](../guides/birds.md#son-travail-est-fusionné) | Rien |
| `○` *idle* (au repos) | Il est là, sans rien à faire | ![](../../../../../public/birds/resting.webp) [Il dort](../guides/birds.md#il-est-au-repos) | Rien |
| `◌` *ended* (terminé) | Sa session est terminée. `.` montre ou cache ces agents-là | Aucun. Un lead qui dirige des agents, ou un agent d'une mission ouverte, garde son oiseau, endormi | Rien |

**Les deux écrans ne disent pas toujours la même chose.** L'œuf veut dire : des commits à lire. Un résultat sans
commit, ou une question à l'agent qui dirige, ne se voit que sur l'arbre : là, l'oiseau dort. Pour ne rien
manquer, fiez-vous à la première ligne de l'écran principal, ou à Messages (`M`, c'est-à-dire `maj` et `m`).

<!-- re-read with the next release: a result with no commit has the egg, and an agent that asked the one above it
sits awake. The rows *to read* and *asked* of the table, *idle* for a session that said nothing yet, and the
paragraph above. -->

Dans la liste de gauche, il n'y a que `◉`, `●` et, pour tout le reste, `○` : c'est le mot qui les distingue.

Un `◐` jaune à côté de l'état veut dire qu'il aimerait [votre avis](../guides/answer-an-agent.md#donner-votre-avis),
mais continue. Un `✉` veut dire qu'un message pour lui n'est pas encore arrivé ; en rouge, qu'un message n'a pas pu lui
être remis.

*to close* (à clore) dit que sa mission est finie : [rangez-la](../guides/tidy-up.md#clore-une-mission) quand vous voulez.

<!-- re-read with the next release: on a narrow card these words get shorter: "prep 6 s", "your yes?", "no start". -->

Pendant que volee [prépare sa copie](../guides/give-work.md#savoir-où-il-travaille), un agent n'a pas démarré :

| Mot | Ce qu'il veut dire |
| --- | --- |
| *preparing* (en préparation) | Les paquets s'installent |
| *needs your yes* (il faut votre accord) | Les commandes que vous aviez acceptées ont changé depuis. L'agent attend votre nouvel accord. `↵` montre ce qui a changé |
| *did not start* (n'a pas démarré) | Une commande a échoué. `↵` montre pourquoi, et ce que vous pouvez faire |

## Ce qu'un agent a lancé

<!-- re-read with the next release: what an agent runs is read under its card and in the list, by a clear name (what
the agent said the command is for, or its program and what it works on), three lines at most, with since when. What
has ended goes away. A failure says "failed, exit 2" and stays in red until the agent launches something else or ends
its turn. volee says "stopped" for a command the agent stopped itself, and "ended" when nothing told how it ended. A
command the agent waits for is shown too, no more only those left in the background. The command as it was typed is
shown only in a request for permission. To check: "One that failed has a ✗". Known limit: after the left arrow in a
session that has no role in volee, the command it left in the background goes on, and volee no longer shows it. -->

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

`J` (`maj` et `j`) liste ce qui a été décidé et fait. Une colonne dit par qui :

| Mot | Qui |
| --- | --- |
| *you* | Vous l'avez demandé |
| *lead* | Un lead l'a fait |
| *agent* | Un autre agent l'a fait |
| *auto* | volee l'a fait de lui-même, comme une fusion que [vos règles](rules.md#fusionner-tout-seul) permettent |
| Rien | Un réglage a été changé : la ligne dit d'où |

Dans un terminal étroit, c'est écrit sous la liste, pour la ligne choisie. Le Journal n'écrit pas que vous avez mis fin à un
agent.

![Le Journal s'ouvre après une fusion. Sa première ligne est cette fusion, et le bas de la fenêtre dit qui l'a demandée. La sélection va ensuite à la ligne la plus ancienne, une autre fusion.](../../../../../public/films/journal.webp)
*La ligne la plus récente est en haut. Sous la liste, _you_ (vous) dit qui l'a fait.*

Les signes des actions d'une mission sont dans [Mener une mission](../guides/run-a-mission.md#voir-où-elle-en-est).
