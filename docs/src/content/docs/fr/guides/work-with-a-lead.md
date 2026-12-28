---
title: Travailler avec un lead
description: Laisser un agent distribuer le travail aux autres, et savoir ce qu'il peut faire à votre place.
---

Un **lead** est un agent qui en lance d'autres pour vous, les suit, et vous dit où en sont les choses.
Vous n'en avez pas besoin pour utiliser volee : [Les rôles](roles.md) dit quand il aide, et quand un seul
agent suffit.

## En lancer un

1. Dans volee, tapez `espace`, `a`, `l`, l'un après l'autre.
2. Donnez-lui un nom, et dites ce que vous aimeriez. Vous pouvez laisser cette ligne vide.
3. `↵` le lance. Sa conversation s'ouvre dans volee : `i` pour lui écrire.

**Rien à demander pour l'instant ?** Il commence alors par faire un tour, sans rien changer : les
sessions sans rôle, les copies déjà fusionnées, les travaux finis que personne n'a lus. Il termine en
vous demandant quoi en faire.

C'est un agent comme les autres, et il utilise votre quota comme les autres.

**Il a pour consigne de ne pas écrire de code, et volee ne le vérifie pas.** Il démarre sans ses outils
d'édition, mais il garde le terminal, et une commande peut écrire un fichier.

<!-- PICTURE: the tree with a lead, two missions, their workers, one that waits.
     Recorded screen: shell_tests__tree_120x40. -->

## Lui demander quelque chose

Parlez-lui comme à la personne qui mène une équipe :

> Le total des remboursements est faux sur la page de commande, et trois liens ne marchent plus dans le
> guide. Fais corriger les deux.

Pour chaque chose, il ouvre une **mission** : un but, et l'agent qui y travaille. Quand le but est grand,
il met à sa tête un **coordinateur**, un agent qui partage le but entre plusieurs autres. Ce qui ne
dépend pas du reste se fait en même temps.

`↵` puis `i` vous ramène à lui à tout moment. `w` lui écrit sans ouvrir sa conversation.

Vous pouvez ouvrir de la même façon les agents sous ses ordres, et leur parler vous-même. Si vous changez
ce que fait l'un d'eux, dites-le aussi au lead.

## Suivre sans tout lire

L'arbre montre qui travaille pour qui : le lead, ses missions, leurs agents.

- **Le rouge**, c'est toujours vous. Une autorisation, et au départ une question aussi, vient à vous,
  quel que soit celui pour qui l'agent travaille. Messages les réunit toutes : [répondez là, ou dans la
  conversation](answer-an-agent.md).
- **Un cas passe d'abord par le lead** : un agent qui s'arrête sur une question dans ses propres mots,
  comme « je continue ? », sans la poser vraiment. Celui au-dessus de lui a cinq minutes pour répondre.
  Ensuite, c'est vous qu'il attend.
- **Le lead entend le reste.** Quand un agent sous ses ordres finit, échoue ou demande quelque chose,
  volee le dit au lead, et le réveille s'il est au repos. Pour garder les comptes rendus jusqu'à son
  prochain tour, changez *reports* (comptes rendus) dans les réglages (`,`).
- `+` sur une mission montre ses étapes, et ce que chacune a donné.

`M` (`maj` et `m`), puis `tab`, montre ce que les agents se sont écrit. Vous n'avez pas à le lire.

## Prendre le résultat

Une mission fait une seule branche par projet, quel que soit le nombre d'agents qui y ont travaillé. Vous
la lisez une fois que tout le monde a fini, et vous [la fusionnez](read-and-merge.md) vous-même.

Vous pouvez aussi le dire au lead : « fusionne la mission des remboursements », puis « clos-la ».

## Ce qu'un lead peut faire à votre place

| Qui peut | Vous | Un lead | Un autre agent |
| --- | --- | --- | --- |
| Autoriser une commande | Oui | Non | Non |
| Répondre à la question d'un autre agent | Oui | Seulement si vous l'activez, et seulement pour les agents sous ses ordres | Non |
| Donner un avis | Oui | Non | Non |
| Fusionner | Oui | Le travail sous ses ordres. Pas si ses derniers tests ont échoué, ni tant que les vérifications de sa pull request échouent ou tournent encore. Si GitHub n'en montre aucune à volee, ce n'est pas refusé | Non |
| Changer le modèle ou l'effort d'un agent | Oui | Les agents sous ses ordres | Non |
| Changer ce qu'un agent peut faire sans demander | Oui | Non | Non |
| Mettre fin à un agent dont le travail est livré, et ranger sa copie | Oui | Un agent sous ses ordres | Seulement le coordinateur de sa mission |
| Clore une mission | Oui | Une mission sous ses ordres, ou qu'aucun autre lead n'a | Non |
| Lancer un agent | Oui | Oui | **Oui** |
| Lancer un lead | Oui | Oui | Non |

**Un lead a pour consigne de ne fusionner, ou de ne clore, que si vous le demandez.** volee ne peut pas
vérifier que vous l'avez fait : il note qui a fusionné.

**N'importe quel agent peut en lancer un autre**, et cela dépense votre quota. Aucun réglage ne l'empêche
aujourd'hui. Un lead a pour consigne de ne pas dépasser trois à la fois sans votre oui ; volee ne le
vérifie pas.

Vous n'êtes pas tenu par les règles du lead : volee vous laisse fusionner quand des tests ont échoué, et
vous montre qu'ils ont échoué. Il ne vous montre pas les [vérifications de votre hébergeur de
code](../reference/code-hosts.md). Une règle vaut pour vous deux : un projet qui est chez un hébergeur de
code se fusionne [par une pull request ouverte](read-and-merge.md#fusionner).

## Le laisser répondre aux questions pour vous

Désactivé au départ. `,` ouvre les réglages : *the lead answers for me* (le lead répond pour moi). volee
demande votre `y`.

**Son oui vaut alors le vôtre**, même pour publier. Il ne répond jamais à une demande d'autorisation. Vous
pouvez toujours répondre le premier. Quand le lead ne dit rien pendant deux minutes, la question vous
appelle.

Il a pour consigne de vous laisser toute question où l'on risque de perdre quelque chose, comme une
suppression. Cela non plus, volee ne peut pas le vérifier : une question est un texte libre.

Pour un seul agent, tapez `,` puis `tab` sur lui : *the lead answers* (le lead répond), oui ou non.

## Mettre vos propres sessions sous ses ordres

Vous avez déjà des agents au travail ? Le lead peut les reprendre. Ils restent où ils sont, dans la même
conversation.

1. Sélectionnez l'agent, et tapez `L` (`maj` et `l`).
2. Choisissez sa place : worker de ce lead, nouvelle mission sous ses ordres, ou worker d'une de ses
   missions.
3. `↵`.

Dès lors, volee prévient le lead quand cet agent s'arrête, échoue ou demande quelque chose, et le lead
peut lui donner l'étape suivante.

Rien n'est tapé dans l'agent. Il apprend sa nouvelle place en une phrase, à son prochain tour. Pour le lui
dire maintenant, tapez `t` dans la même fenêtre.

La fenêtre a deux autres choix : *make it a lead* (en faire un lead), pour une session à qui vous voulez
parler, et *on its own* (seul), qui retire le rôle. Une session dont vous faites un lead garde ses outils
d'édition.

<details><summary>Mettre fin à un lead</summary>

`espace`, `a`, `k`, comme pour n'importe quel agent. Ses missions restent, et leurs agents aussi. Lancez
un autre lead quand vous voulez, et reliez-les à lui avec `L`.

</details>

## Ensuite

[Ranger](tidy-up.md), une fois la mission finie.
