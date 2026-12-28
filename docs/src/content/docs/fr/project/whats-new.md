---
title: Les nouveautés
description: Ce que chaque version de volee a apporté, et ce qu'il faut savoir avant de mettre à jour.
---

Les principaux changements, du plus récent au plus ancien. La liste complète, avec les corrections et les limites
connues de chaque version, est dans le [journal des versions](../../../../../../CHANGELOG.md) (en anglais).

[La mise à jour](../reference/update.md) se fait toujours de la même façon. Sous une version, **À savoir** dit ce
qu'elle a de particulier.

<!-- The date of 0.30.0 goes in its title, here and on the English page, the day it is published. -->

## 0.30.0

**Un seul écran.** L'arbre de vos agents est toujours là. Messages, le Journal et les Worktrees s'ouvrent
par-dessus, et `esc` vous ramène là où vous étiez.

- La ligne du haut dit qui vous attend, et depuis quand. `n` passe au suivant.
- Vous choisissez une réponse, puis `↵` l'envoie. Pendant cinq secondes, `u` annule l'envoi.
- `/` ne montre que certains agents : ceux qui attendent, ceux d'un projet ou d'une mission, ou ceux qui
  correspondent à un mot.
- Un agent peut demander votre avis sur une page ou une image, et continuer sans attendre.
- volee vous appelle quand un agent finit son tour par une question alors qu'une commande tourne encore
  derrière lui. Avant, il pouvait attendre en silence.

**À savoir :**

- **Cette version change la base de données**, et un volee plus ancien refuse ensuite de l'ouvrir. Pour pouvoir
  revenir en arrière, [faites d'abord une copie](../reference/update.md#avant-de-mettre-à-jour-si-vous-risquez-de-vouloir-revenir).
- `1` à `5` ne changent plus d'écran : `v` montre l'arbre sous forme de liste, `M` ouvre Messages, `J` le Journal,
  `W` les Worktrees.
- On ne répond plus à une demande d'autorisation depuis l'arbre : `M` l'ouvre, pour que vous la lisiez en entier.

## 0.29.0, 28 décembre 2026

**Les oiseaux ont leur arbre.** Un grand chêne, où chaque mission est une branche et garde sa place d'un jour à
l'autre.

- Dans le nid d'un agent, vous voyez ce qu'il a lancé, et en rouge ce qui a échoué.
- Une mission close laisse une coupe sur le tronc, d'où une nouvelle branche peut pousser.
- `,` ouvre les réglages depuis les oiseaux aussi.

**À savoir :** la première fois, chacun a une nouvelle place parmi les oiseaux.

## 0.28.0, 28 décembre 2026

**Vous changez les réglages pendant que tout tourne.**

- `,` ouvre les réglages de volee. Il n'y a aucun fichier à modifier, et rien à redémarrer.
- `tab`, dans cette fenêtre, ouvre ceux d'un agent : son modèle, son niveau d'effort, ce qu'il peut faire. L'agent
  garde sa conversation.
- `espace a n` donne un meilleur nom à une mission.
- Les agents se partagent d'eux-mêmes le travail quand des parties peuvent avancer ensemble : trois à la fois au
  plus, sans votre accord.

**À savoir :** seuls les agents lancés depuis cette version savent se partager le travail.

## 0.27.0, 28 décembre 2026

**Vous ouvrez une conversation pour la lire, et vous n'y écrivez que si vous le voulez.**

- `↵` l'ouvre dans une fenêtre, où rien de ce que vous tapez ne parvient à l'agent. `i` permet d'écrire.
- `]` et `[` passent à l'agent suivant ou au précédent, `d` montre ses changements, `f` prend tout l'écran.
- Si l'agent s'en va au milieu de votre phrase, la phrase reste à l'écran.
- `+` sur une mission dit en quelques phrases où elle en est.

**À savoir :** tapez `i` avant d'écrire, et `ctrl+q` pour cesser d'écrire.

## 0.26.0, 28 décembre 2026

**Rien ne vous attend plus en silence.**

- Un agent qui finit par « j'attends votre feu vert » est compté, et sonne comme celui qui pose une question.
- Ce qui attend encore au bout d'une demi-heure sonne une seconde fois, mais jamais pendant vos heures de silence.
- Messages montre chaque demande en entier, et l'histoire de ce que vos agents se sont écrit.
- Un agent a les mêmes couleurs partout, jusqu'à ce que sa mission soit close.

**À savoir :** cette version change la base de données. Acceptez la mise à jour de la connexion que volee vous
propose.

## 0.25.0, 27 décembre 2026

**Vous dites ce que vous voulez, et vous voyez ce que cela a donné.**

- Tout travail est une mission, avec une liste d'actions : faites, en cours, à venir.
- Un agent propose ce qui pourrait venir ensuite. Vous le lancez avec un chiffre, ou pas du tout.
- `volee fix` rassemble ce qui ne va pas dans un projet, pour sa prochaine version.
- Les oiseaux viennent d'eux-mêmes quand vous faites une pause.

**À savoir :** volee choisit le modèle quand vous n'en nommez aucun, et dit pourquoi.

## 0.24.0, 25 décembre 2026

**Une mission a une seule branche, quel que soit le nombre d'agents qui y ont travaillé.**

- Vous la lisez et vous la fusionnez une seule fois.
- `w` écrit à un agent sans l'ouvrir. `A` reprend ceux qu'un redémarrage a coupés.
- Les paquets peuvent être installés avant qu'un agent démarre, une fois que vous l'avez accepté.
- Vous pouvez sélectionner et copier du texte à la souris.
- `b` montre vos agents sous forme d'oiseaux.

**À savoir :** cette version change la base de données. Les versions 0.24.1 à 0.24.3 ont ajouté de quoi mettre de
côté un ancien travail, et rendu volee plus strict sur ce que vous seul décidez.

## 0.23.0, 24 décembre 2026

**Vous restez dans volee.**

- Les changements, et chaque agent, s'ouvrent à l'intérieur.
- Un badge rouge dit que quelque chose vous attend pendant que vous êtes dans une conversation.
- Vous pouvez lire ce que vos agents s'écrivent.
- volee marche aussi dans tuios, et utilise beaucoup moins votre processeur.

**À savoir :** cette version change la base de données, et le détail de ce que vos agents ont fait est gardé 14
jours. [Vous pouvez tout garder](../reference/settings.md#history).

## 0.22.0, 24 décembre 2026

**Les agents se tiennent au courant, et vous aussi.**

- L'agent qui dirige un worker est prévenu quand ce worker finit, échoue ou pose une question.
- Un son vous appelle pour une question.
- Chaque agent a une ligne qui dit à quoi il sert, et montre ce qu'il a lancé.
- Un lead peut répondre à votre place aux questions de ses agents, si vous le permettez.

**À savoir :** cette version change la base de données.

## 0.21.0 et 0.20.0, décembre 2026

- Vous pouvez clore une mission et ranger ce qu'elle laisse depuis la ligne de commande.
- Une question s'affiche en même temps dans volee et dans le terminal : la première réponse compte.

## 0.19.0, 16 décembre 2026

**volee repart sur une nouvelle base** : il observe les agents que vous avez, et ne tient plus leurs terminaux.

- Les autorisations, les questions et les travaux finis sont sur un seul écran.
- Un démarrage guidé trouve vos projets.
- La version 0.19.1 l'a fait marcher dans n'importe quel terminal, et a donné un rôle à chaque session.

**À savoir :** cette version ne lit pas les données des versions précédentes. Pour celles-ci, de la 0.1.0 à la
0.18.0, voyez le [journal des versions](../../../../../../CHANGELOG.md) (en anglais).
