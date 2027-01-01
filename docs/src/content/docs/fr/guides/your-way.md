---
title: Votre façon de travailler
description: Lancez vos agents comme aujourd'hui, et volee montre qui a besoin de vous. Le reste est là si vous le voulez, un morceau à la fois.
---

**volee ne vous demande pas de travailler autrement.** Il montre les agents que vous lancez comme aujourd'hui. Tout le
reste est facultatif, et aucune page de ce guide ne décrit la seule bonne méthode.

## L'usage le plus simple

1. Lancez vos agents dans vos terminaux, comme avant.
2. Une fois volee [en place](../start/first-start.md), gardez-le ouvert dans un autre.
3. Sa ligne du haut nomme celui qui a besoin de vous. Répondez dans le terminal de cet agent, comme avant, ou [depuis
   volee](answer-an-agent.md).

Il n'y a rien d'autre à apprendre, et vous pouvez en rester là pour de bon.

## Ce que vous pouvez ajouter

Chaque ligne se suffit. Vous pouvez en prendre une sans les autres, pour une seule tâche, et vous arrêter où vous
voulez.

| Vous pouvez ajouter | À quoi ça sert | Utile quand | Inutile quand |
| --- | --- | --- | --- |
| [Un agent lancé depuis volee](give-work.md) : `espace`, `a`, `w` | Il travaille dans sa propre copie du projet. Vos fichiers ne bougent pas | Vous voulez continuer à travailler pendant ce temps | Vous le voulez dans votre dossier, sous vos yeux |
| Plusieurs à la fois : les mêmes touches, une fois pour chacun | Ils n'écrasent pas les fichiers des autres | Les tâches n'ont aucun rapport entre elles | Une tâche a besoin du résultat d'une autre : un seul agent les fait à la suite |
| [Un coordinateur](run-a-mission.md) : `espace`, `a`, `m` | Un agent qui mène une mission : il partage un objectif entre plusieurs agents. Vous lisez un seul changement par projet | Les parties peuvent avancer en même temps, ou touchent plusieurs projets | Un seul agent peut faire les parties l'une après l'autre |
| [Un lead](work-with-a-lead.md) : `espace`, `a`, `l` | Un agent qui parle avec vous et suit tout : il lance les autres agents, les suit et vous tient au courant | Vous passez votre temps à dire à vos agents quoi faire ensuite | Vous aimez les suivre vous-même |

Chaque agent que vous ajoutez utilise votre quota, un coordinateur et un lead aussi. [Qui est qui](roles.md) montre
chacun à l'écran.

**Vous rencontrerez le mot *mission*.** Un travail confié depuis volee ouvre une mission ou en rejoint une, même avec un
seul agent. Avec un seul agent, vous n'avez pas de mission à gérer. Vous lisez son travail et vous le fusionnez, puis,
quand vous voulez, vous pouvez [clore la mission](tidy-up.md#clore-une-mission) pour ranger sa copie. Un agent que vous
ouvrez vous-même n'est dans aucune mission, sauf si vous l'y mettez.

## Changer d'avis

Vous pouvez arrêter en cours de route et revenir à l'usage le plus simple.

| Vous ne voulez plus | Faites | Ce que devient le travail |
| --- | --- | --- |
| D'un agent, d'un coordinateur ou d'un lead | Sélectionnez-le, puis `espace`, `a`, `k`, et `y` | Il s'arrête là où il en est. Sa conversation est gardée, et sa copie aussi, à [une exception près](tidy-up.md#arrêter-un-agent). Les agents qu'il a lancés depuis volee continuent |
| Du rôle donné à l'une de vos propres sessions | Sélectionnez-la, `L` (`maj` et `l`), puis *on its own* (seule) | La session continue, et seule sa place dans volee change |
| De volee | `q`, ou [tout enlever](../start/security.md#tout-enlever) | Vos agents continuent. Vos projets et leurs branches restent |

Pour reprendre sans volee une conversation arrêtée, tapez `claude --resume` dans le dossier où l'agent travaillait.

## Choisir ce que fait volee

| Quoi | Au départ | Pour le changer |
| --- | --- | --- |
| Une deuxième IA relit chaque travail fini | Désactivé, tant que vous ne l'avez pas choisi. Une installation qui le faisait déjà le garde activé | `,` puis *automatic review* (relecture automatique) |
| Une IA explique un changement, avec des schémas | Seulement quand vous tapez `a` sur un travail | `,` puis *explanation of a change* (explication d'un changement) |
| La langue dans laquelle l'IA vous écrit | Demandée au premier démarrage | `,` puis *language of the AI* (langue de l'IA) |
| Ce que volee fait de lui-même : clore une mission finie, un lead neuf, et le reste | Il propose, et vous dites oui ou non | `,`, `tab`, puis [les bonnes pratiques](good-practice.md) : *does it* (le fait), *proposes* (propose) ou *nothing* (rien), pour tout ou ligne par ligne |
| Qui répond aux questions de vos agents | Vous | `,` puis [*the lead answers for me*](work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous) (le lead répond pour moi) |
| Le son | Seulement pour une question | `,` puis [les sons](make-it-yours.md#choisir-quand-il-vous-appelle) |
| Les oiseaux | Après cinq minutes sans une touche | `espace`, `u`, `b`, puis un délai ou *never* (jamais) |
| Le modèle d'un agent que vous lancez | volee en propose un | La fenêtre qui le lance, ou [plus tard](give-work.md#changer-son-modèle-ou-ce-quil-peut-faire), avec `S` sur l'agent |
| Ce que volee dit à chaque rôle | Les consignes de volee | [Les vôtres, avant les siennes](make-it-yours.md#changer-la-façon-de-travailler-de-vos-agents) |
| Les touches que volee garde pour lui pendant que vous écrivez à un agent | `ctrl+q`, pour arrêter d'écrire | [`view`](../reference/settings.md#view), dans votre fichier de réglages. Aucune autre touche ne se change |

Vos agents peuvent suivre vos habitudes aussi : [dites-leur comment vous
travaillez](make-it-yours.md#changer-la-façon-de-travailler-de-vos-agents).

## Ensuite

[Répondre à un agent](answer-an-agent.md), la seule chose que vous ferez tous les jours.
