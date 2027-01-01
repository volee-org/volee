---
title: Travailler avec un lead
description: Laisser un agent distribuer le travail aux autres, et savoir ce qu'il peut faire à votre place.
---

Un **lead** est un agent qui en lance d'autres pour vous, suit leur travail et vous tient au courant.
Vous pouvez utiliser volee sans lead : [Qui est qui](roles.md) dit quand il aide, et quand un seul agent
suffit.

## Lancer un lead

1. Dans volee, tapez `espace`, `a`, `l`, l'un après l'autre.
2. Donnez-lui un nom et dites ce que vous voulez. Vous pouvez laisser cette ligne vide.
3. Lancez-le avec `↵`. Sa conversation s'ouvre dans volee : tapez `i` pour lui écrire.

**Rien à demander pour l'instant ?** Il commence alors par faire l'état des lieux, sans rien changer : les
sessions sans rôle, les copies déjà fusionnées, les travaux finis que personne n'a lus. Il finit en vous
demandant quoi en faire.

C'est un agent comme les autres, et il utilise votre quota comme les autres.

**Son nom ne vous convient pas ?** `espace`, `a`, `n` lui en donne un autre, et `volee rename` aussi. Tous les
écrans montrent alors le nouveau nom, et l'ancien le retrouve encore. Vous seul renommez un lead, jamais un agent.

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

C'est la même mission que celle que vous ouvrez vous-même avec `espace`, `a`, `w` ou `espace`, `a`, `m`, et vous
pouvez toujours en ouvrir une ainsi sous votre lead. Le lead ouvre des missions et lance des agents sans vous
demander. Il ne fusionne un travail, et ne clôt une mission, que si vous le lui demandez.

`↵` puis `i` vous ramène à lui à tout moment. `w` lui écrit sans ouvrir sa conversation.

Vous pouvez ouvrir de la même façon les agents sous ses ordres et leur parler vous-même. Si vous changez
ce que fait l'un d'eux, dites-le aussi au lead.

## Suivre sans tout lire

L'arbre montre qui travaille pour qui. Le lead est en haut d'un tronc. Chaque mission est une branche d'un côté
du tronc, et garde ce côté. Chaque agent est une carte qui garde sa place, quoi que fasse l'agent. Sous une carte,
ce que l'agent fait tourner.

Quand la place manque, les cartes raccourcissent ensemble, et la ligne la moins utile part d'abord : la courbe,
puis le modèle. Ensuite, les missions au repos deviennent une seule carte chacune. Alors seulement l'arbre
défile, et son cadre compte les agents hors de vue, en rouge quand l'un d'eux vous attend.

- **Le rouge veut toujours dire qu'on vous attend.** C'est à vous que s'adressent les demandes
  d'autorisation et, au départ, les questions, peu importe qui dirige l'agent. Messages les réunit toutes :
  [répondez là, ou dans la conversation](answer-an-agent.md).
- **Un seul cas passe d'abord par le lead** : un agent finit son tour par une question dans ses propres mots,
  comme « je continue ? », sans la poser vraiment. L'agent qui le dirige a cinq minutes pour répondre.
  Ensuite, c'est vous qu'il attend.
- **Le lead est informé du reste.** Quand un agent sous ses ordres finit, échoue ou demande quelque chose,
  volee prévient le lead et le réveille s'il est au repos. Pour garder les comptes rendus jusqu'à son
  prochain tour, changez *reports* (comptes rendus) dans les réglages (`,`). Un agent arrêté par une limite
  d'utilisation fait un seul compte rendu, et ne réveille personne : réveiller le lead dépenserait ce qui reste.
- `+` rapproche la vue de ce que vous avez sélectionné, un cran à la fois : une mission, puis un agent et ses
  dernières actions.

`M` (`maj` et `m`), puis `tab`, montre ce que les agents se sont écrit. Vous n'êtes pas obligé de le lire.

**Avec deux leads ou plus**, l'arbre montre un lead à la fois. Une rangée d'onglets nomme chacun, avec ce qui
compte le plus sous lui : qui attend, le travail fini, combien travaillent. `]` et `[` passent de l'un à l'autre,
et un chiffre va droit à l'un d'eux. `v` donne la liste de tous les agents.

![Un deuxième lead, night, vient d'être lancé. Une rangée d'onglets est au-dessus de l'arbre : lead, night, on their own. L'arbre montre night seul. Le crochet ouvrant montre le premier lead avec ses missions, le crochet fermant revient à night, et le crochet fermant encore une fois montre les agents seuls.](../../../../../public/films/lead-tabs.webp)
*Un lead à la fois. Chaque onglet dit qui attend sous lui.*

**Un lead qui dure des jours devient lourd.** Sa conversation s'allonge, et chaque tour coûte plus cher. volee
peut lui ouvrir [une conversation neuve](good-practice.md#un-lead-devenu-lourd), avec ses notes, si vous le
choisissez.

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
| Changer le modèle ou le niveau d'effort d'un agent | Oui | Pour les agents sous ses ordres | Non |
| Changer ce qu'un agent peut faire sans demander | Oui | Non | Non |
| Mettre fin à un agent dont le travail est livré, et supprimer sa copie | Oui | Pour les agents sous ses ordres | Seulement le coordinateur de sa mission |
| Clore une mission | Oui | Une mission sous ses ordres, ou une mission qu'aucun lead en marche ne dirige | Non |
| Lancer un agent | Oui | Oui | **Oui** |
| Lancer un lead | Oui | Oui | Non |

**volee refuse la fusion à un lead** quand les derniers tests ont échoué, ou tant que les vérifications de la
pull request échouent, tournent encore ou ne peuvent pas être lues. Si volee ne voit aucune vérification, le lead
peut fusionner. Juste après un push, volee attend deux minutes avant de dire qu'un projet n'en a pas.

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

C'est désactivé au départ. Ouvrez les réglages avec `,` et activez *the lead answers for me* (le lead répond
pour moi). volee vous demande de confirmer avec `y`.

**Son oui vaut alors le vôtre**, même pour publier. Il ne répond jamais à une demande d'autorisation. Vous
pouvez toujours répondre avant lui. S'il ne dit rien pendant deux minutes, volee vous appelle.

Tant que c'est activé, la ligne du haut dit `the lead answers for you` (le lead répond pour vous), avec la touche
qui le reprend. Claude Code peut encore vous demander avant une fusion : les réglages le disent, et `volee doctor`
aussi.

Il doit vous laisser toute question où l'on risque de perdre quelque chose, comme une suppression. Mais
volee ne peut pas vérifier qu'il le fait : une question est un texte libre.

Pour un seul agent, sélectionnez-le, puis tapez `S` (`maj` et `s`) : *the lead answers* (le lead répond), oui ou
non.

## Mettre vos propres sessions sous ses ordres

Vous avez déjà des agents au travail ? Le lead peut les prendre en charge. Ils restent où ils sont, dans la même
conversation.

1. Sélectionnez l'agent et tapez `L` (`maj` et `l`).
2. Choisissez sa place : worker de ce lead (un agent qui fait un travail pour lui), nouvelle mission sous ses ordres, ou worker d'une de ses
   missions.
3. Validez avec `↵`.

Dès lors, volee prévient le lead quand cet agent finit, échoue ou demande quelque chose, et le lead
peut lui donner l'action suivante.

volee n'écrit rien dans la zone de saisie de l'agent. L'agent apprend sa nouvelle place en une phrase, à son
prochain tour. Pour qu'il la connaisse tout de suite, tapez `t` dans la même fenêtre.

La fenêtre propose deux autres choix : *make it a lead* (en faire un lead), pour une session à qui vous voulez
parler, et *on its own* (seul), qui retire le rôle. Une session dont vous faites un lead garde ses outils
d'édition.

<details><summary>Mettre fin à un lead</summary>

Sélectionnez-le, puis tapez `espace`, `a`, `k` et `y`, comme pour n'importe quel agent. Ses missions et leurs
agents restent. Vous pouvez lancer un autre lead quand vous voulez et les lui relier avec `L`.

</details>

## Ensuite

[Ranger](tidy-up.md), une fois la mission finie.
