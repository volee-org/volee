---
title: Travailler avec un lead
description: Laisser un agent distribuer le travail aux autres, et savoir ce qu'il peut faire à votre place.
---

Un **lead** est un agent qui en lance d'autres pour vous, suit leur travail et vous tient au courant.
Vous pouvez utiliser volee sans lead : [Les rôles](roles.md) dit quand il aide, et quand un seul agent
suffit.

## Lancer un lead

1. Dans volee, tapez `espace`, `a`, `l`, l'un après l'autre.
2. Donnez-lui un nom et dites ce que vous voulez. Vous pouvez laisser cette ligne vide.
3. Lancez-le avec `↵`. Sa conversation s'ouvre dans volee : tapez `i` pour lui écrire.

**Rien à demander pour l'instant ?** Il commence alors par faire l'état des lieux, sans rien changer : les
sessions sans rôle, les copies déjà fusionnées, les travaux finis que personne n'a lus. Il finit en vous
demandant quoi en faire.

C'est un agent comme les autres, et il utilise votre quota comme les autres.

**Il ne doit pas écrire de code : c'est sa consigne, mais volee ne vérifie pas qu'il la suit.** Il démarre
sans ses outils d'édition, mais il garde le terminal, et une commande peut écrire un fichier.

<!-- PICTURE: the tree with a lead, two missions, their workers, one that waits.
     Recorded screen: shell_tests__tree_120x40. -->

## Lui demander quelque chose

Parlez-lui comme à la personne qui mène une équipe :

> Le total des remboursements est faux sur la page de commande, et trois liens ne marchent plus dans le
> guide. Fais corriger les deux.

Pour chaque demande, il ouvre une **mission** : un objectif, et l'agent qui y travaille. Si l'objectif est
gros, il le confie à un **coordinateur**, qui le répartit entre plusieurs agents. Les tâches
indépendantes avancent en même temps.

`↵` puis `i` vous ramène à lui à tout moment. `w` lui écrit sans ouvrir sa conversation.

Vous pouvez ouvrir de la même façon les agents sous ses ordres et leur parler vous-même. Si vous changez
ce que fait l'un d'eux, dites-le aussi au lead.

## Suivre sans tout lire

<!-- re-read with the next release: the tree is drawn around a trunk at every width: the lead on top, a branch for
each mission on one side of the trunk, and a card for each agent that keeps its place whatever the agent does. Under a
card, what the agent runs. A narrow terminal no longer shows an indented list. With several leads, selecting a lead
lights up its missions and their agents, and selecting an agent lights its way up to its lead. -->

L'arbre montre qui travaille pour qui : le lead, ses missions, leurs agents.

- **Le rouge veut toujours dire qu'on vous attend.** C'est à vous que s'adressent les demandes
  d'autorisation et, au départ, les questions, peu importe qui dirige l'agent. Messages les réunit toutes :
  [répondez là, ou dans la conversation](answer-an-agent.md).
- **Un seul cas passe d'abord par le lead** : un agent finit son tour par une question dans ses propres mots,
  comme « je continue ? », sans la poser vraiment. L'agent qui le dirige a cinq minutes pour répondre.
  Ensuite, c'est vous qu'il attend.
- **Le lead est informé du reste.** Quand un agent sous ses ordres finit, échoue ou demande quelque chose,
  volee prévient le lead et le réveille s'il est au repos. Pour garder les comptes rendus jusqu'à son
  prochain tour, changez *reports* (comptes rendus) dans les réglages (`,`).
- `+` sur une mission montre ses actions et ce que chacune a donné.

`M` (`maj` et `m`), puis `tab`, montre ce que les agents se sont écrit. Vous n'êtes pas obligé de le lire.

## Prendre le résultat

Une mission crée une seule branche par projet, quel que soit le nombre d'agents qui y ont travaillé. Vous
la lisez quand tout le monde a fini, et vous [la fusionnez](read-and-merge.md).

Ou vous demandez au lead de le faire : « fusionne la mission des remboursements », puis « clos-la ».

## Ce qu'un lead peut faire à votre place

| Qui peut | Vous | Un lead | Un autre agent |
| --- | --- | --- | --- |
| Autoriser une commande | Oui | Non | Non |
| Répondre à la question d'un autre agent | Oui | Seulement si vous l'avez permis, et pour les agents sous ses ordres | Non |
| Donner un avis | Oui | Non | Non |
| Fusionner | Oui | Le travail de ses agents, à la condition ci-dessous | Non |
| Changer le modèle ou l'effort d'un agent | Oui | Pour les agents sous ses ordres | Non |
| Changer ce qu'un agent peut faire sans demander | Oui | Non | Non |
| Mettre fin à un agent dont le travail est livré, et supprimer sa copie | Oui | Pour les agents sous ses ordres | Seulement le coordinateur de sa mission |
| Clore une mission | Oui | Une mission sous ses ordres, ou une mission qu'aucun lead en marche ne dirige | Non |
| Lancer un agent | Oui | Oui | **Oui** |
| Lancer un lead | Oui | Oui | Non |

<!-- re-read with the next release: while your lead may answer for you, the settings will say that Claude Code may still ask you before a merge, and `volee doctor` says it too. A lead is held to the checks as an automatic merge is: refused when a check fails or cannot be read, and right after a push volee waits two minutes before it says that a project has no checks. To check: "When volee sees no check at all, the lead may merge".
-->

**volee refuse la fusion à un lead** quand les derniers tests ont échoué, ou tant que les vérifications de la
pull request échouent ou tournent encore. Si volee ne voit aucune vérification, le lead peut fusionner.

**Un lead ne doit fusionner, ou clore une mission, que si vous le demandez.** C'est sa consigne. volee ne
vérifie pas que vous l'avez demandé : un lead pourrait donc fusionner sans que vous l'ayez demandé. Le Journal garde le nom de
celui qui a fusionné.

**N'importe quel agent peut en lancer un autre**, et cela dépense votre quota. Aucun réglage ne l'empêche
aujourd'hui. On demande à un lead de ne pas dépasser trois agents à la fois sans votre accord, mais volee ne
le vérifie pas.

Les limites du lead ne s'appliquent pas à vous : volee vous laisse fusionner même si des tests ont échoué, et
vous le signale. Il ne vous montre pas les [vérifications de votre hébergeur de
code](../reference/code-hosts.md). Une règle vaut pour vous deux : un projet qui est chez un hébergeur de
code se fusionne [par une pull request ouverte](read-and-merge.md#fusionner).

## Le laisser répondre aux questions pour vous

<!-- re-read with the next release: Going back with r to an "on" of config.lua for the lead will ask "Let the lead
answer in your place, even to publish or to install?  y yes, I let it   esc no". The top line will say "the lead
answers for you (in config.lua: , changes it)". -->

C'est désactivé au départ. Ouvrez les réglages avec `,` et activez *the lead answers for me* (le lead répond
pour moi). volee vous demande de confirmer avec `y`.

**Son oui vaut alors le vôtre**, même pour publier. Il ne répond jamais à une demande d'autorisation. Vous
pouvez toujours répondre avant lui. S'il ne dit rien pendant deux minutes, volee vous appelle.

Il doit vous laisser toute question où l'on risque de perdre quelque chose, comme une suppression. Mais
volee ne peut pas vérifier qu'il le fait : une question est un texte libre.

Pour un seul agent, sélectionnez-le, puis tapez `,` et `tab` : *the lead answers* (le lead répond), oui ou
non.

## Mettre vos propres sessions sous ses ordres

Vous avez déjà des agents au travail ? Le lead peut les prendre en charge. Ils restent où ils sont, dans la même
conversation.

1. Sélectionnez l'agent et tapez `L` (`maj` et `l`).
2. Choisissez sa place : worker de ce lead, nouvelle mission sous ses ordres, ou worker d'une de ses
   missions.
3. Validez avec `↵`.

Dès lors, volee prévient le lead quand cet agent finit, échoue ou demande quelque chose, et le lead
peut lui donner l'action suivante.

volee n'écrit rien dans la zone de saisie de l'agent. L'agent apprend sa nouvelle place en une phrase, à son
prochain tour. Pour qu'il la connaisse tout de suite, tapez `t` dans la même fenêtre.

La fenêtre propose deux autres choix : *make it a lead* (en faire un lead), pour une session à qui vous voulez
confier ce rôle, et *on its own* (seul), qui retire le rôle. Une session dont vous faites un lead garde ses outils
d'édition.

<details><summary>Mettre fin à un lead</summary>

Sélectionnez-le, puis tapez `espace`, `a`, `k` et `y`, comme pour n'importe quel agent. Ses missions et leurs
agents restent. Vous pouvez lancer un autre lead quand vous voulez et les lui relier avec `L`.

</details>

## Ensuite

[Ranger](tidy-up.md), une fois la mission finie.
