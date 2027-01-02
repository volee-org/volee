---
title: Les nouveautés
description: Ce que chaque version de volee a apporté, et ce qu'il faut savoir avant de mettre à jour.
---

Les principaux changements, du plus récent au plus ancien. La liste complète, avec les corrections et les limites
connues de chaque version, est dans le [journal des versions](../../../../../../CHANGELOG.md) (en anglais).

[La mise à jour](../reference/update.md) se fait toujours de la même façon. Sous une version, **À savoir** dit ce
qu'elle a de particulier.

volee est [en bêta](../start/what-volee-is.md#volee-est-en-bêta) : lisez **À savoir** et les limites connues d'une
version avant de l'installer.

## 0.34.0, 1er janvier 2027

**Un travail fini dit ce qu'il est avant son diff.** Ce qui était demandé, ce que l'agent dit avoir fait et ce que
volee a vérifié, chaque ligne avec le nom de qui le dit.

- **Si vous utilisez la relecture par IA, mettez à jour** : cette version corrige une faille de la session de
  relecture des versions 0.19.0 à 0.33.0.
  [Qui doit mettre à jour, et comment](../start/security.md#de-la-0190-à-la-0330-mettez-à-jour-si-vous-utilisez-la-relecture-par-ia).
- La relecture par IA est maintenant une session que volee lance lui-même, et qui ne fait que lire. `r` et la
  relecture automatique marchent comme avant pour vous. Ce n'est plus le `/code-review` de Claude Code, que vous
  pouvez toujours lancer vous-même.
- `a` dans la fenêtre de relecture demande à un petit modèle d'expliquer le changement : ce qu'il fait, pourquoi,
  où regarder d'abord. Rien n'est écrit tant que vous ne le demandez pas, et le coût est dit avant, sauf si vous
  avez choisi que l'explication soit écrite à l'avance. volee vérifie chaque endroit cité ; le reste est l'avis d'un modèle,
  et il ne bloque rien.
- `d` dans la fenêtre de relecture approuve ce que vous avez lu. Le travail revient dans To review quand l'agent fait
  un nouveau commit.
- Un seul réglage pour la langue dans laquelle une IA vous écrit : `volee language`, ou les réglages (`,`). Les
  écrans de volee restent en anglais.

**À savoir :**

- La base de données ne change pas : la 0.33.0 l'ouvre ensuite.
- Relancez le daemon, puis quittez volee et relancez-le dans chaque fenêtre : `volee daemon stop && volee daemon start`.
- volee vous demande une fois dans quelle langue l'IA vous écrit. `esc` garde ce que volee suppose.

**Limites connues :**

- Quand la configuration git d'un projet nomme un programme (un surveillant de fichiers, un filtre, une commande ssh,
  un hook), git le lance quand volee lit l'état de ce projet, comme tout git le fait là. volee ne les désactive pas
  encore, sauf pour ce que lit la relecture.
- Que la session de relecture ne puisse pas lire hors de la copie qu'elle relit est mesuré sur Claude Code 2.1.358,
  et aucune option de Claude Code ne le promet. Les serveurs MCP de votre compte lui sont listés ; ils n'ont pas été
  appelés en deux essais.
- Dans la fenêtre de relecture, une ligne plus longue que sa colonne finit par `…` : `u` montre une seule colonne,
  deux fois plus large, et `D` ouvre votre propre outil de diff.
- En français, une ligne d'une explication peut commencer par « : ».
- Les autres sont dans le journal des versions, sous « Known limits ».

## 0.33.0, 31 décembre 2026

**Le travail d'un agent se lit comme une pull request.** Une fenêtre montre l'arbre du changement à côté de son diff.
Vous marquez les fichiers que vous avez lus, et vos remarques partent ensemble en une seule demande de correction,
que vous voyez avant son envoi.

- Le travail fini a sa propre fenêtre, To review (`R`), à part de ce qui attend une réponse.
- Avec plusieurs leads, l'arbre en montre un à la fois, avec un onglet pour chacun : `]` et `[` changent d'onglet.
- `volee rename <lead> <new name>` donne un autre nom à un [lead](../guides/roles.md).
- volee coûte moins pendant que vos agents travaillent que la 0.31.0, là où la 0.32.0 coûtait environ deux fois plus.

**À savoir :**

- La base de données ne change pas : la 0.32.0 l'ouvre ensuite.
- `d` sur un travail fini ouvre la fenêtre de relecture. Votre propre outil de diff est `D`, dans cette fenêtre.
- `R` ouvre To review. Le risque relevé à la main est maintenant `K`.
- Les réglages d'un agent sont sur `S`. `,` n'ouvre plus que les réglages de volee et les bonnes pratiques.
- Le travail fini a quitté Messages : `M` garde ce qui attend une réponse.

## 0.32.0, 30 décembre 2026

**volee s'occupe des bonnes pratiques avec vos agents** : ce que recommande la documentation de Claude Code, fait ou
proposé à un moment calme, et seulement là où vous l'avez choisi. [Les bonnes pratiques](../guides/good-practice.md)

- Vous choisissez une position, pour tout, pour un projet ou pour une mission : volee s'en occupe, volee propose, ou
  jamais. Une partie est retenue exprès dans cette version : elle est désactivée, ou elle demande d'abord.
- Les missions closes ont leur propre page, History (`H`).
- Chaque rôle a des consignes que vous pouvez lire et compléter.
- L'IA du premier démarrage est encadrée : [un hook de volee lui refuse ce qu'on ne lui a pas demandé de
  lire](../start/security.md#ce-que-peuvent-faire-les-sessions-dia-de-volee).
- `O` ouvre ce que l'agent sélectionné a lancé, et ce qu'écrit chaque commande.

**À savoir :**

- **Cette version change la base de données**, et la 0.31.0 refuse ensuite de l'ouvrir. Pour pouvoir revenir en
  arrière, [faites d'abord une
  copie](../reference/update.md#avant-de-mettre-à-jour-si-vous-risquez-de-vouloir-revenir), de votre état et de votre
  configuration.
- volee vous pose une fois la question des bonnes pratiques, le curseur sur **volee proposes**. Tant que vous n'avez
  pas répondu, volee ne fait et ne dit rien de nouveau.
- Un compte rendu ou un message qui n'a pas pu être remis après trois essais n'est pas retenté plus tard : une ligne
  rouge du Journal le dit, et Messages dit `NOT arrived`.

## 0.31.0, 29 décembre 2026

**Le nouvel arbre.** Un tronc au milieu, votre lead en haut, une branche par mission, et chaque agent sur une carte
qui garde sa place quoi qu'il fasse. Sous une carte, vous lisez ce que l'agent lance.

- `+` s'approche et `-` revient, de la vue d'ensemble aux cartes, puis dans un lead, une mission ou un [worker](../guides/roles.md).
- `s` change l'ordre de la liste, qui est le même arbre mis en lignes.
- Vous pouvez changer chaque réglage dans volee, même s'il est écrit dans `config.lua` : votre choix l'emporte, les
  deux valeurs sont affichées, et `r` revient au fichier, que volee n'écrit jamais.
- Une fusion automatique attend les vérifications de la pull request : elle est refusée quand l'une échoue ou ne peut
  pas être lue.

**À savoir :**

- La base de données ne change pas. Revenir à la 0.30.0 demande quand même [une copie faite
  avant](../reference/update.md#avant-de-mettre-à-jour-si-vous-risquez-de-vouloir-revenir).
- La relecture automatique est désactivée tant que vous ne l'avez pas choisie, sur une installation neuve : elle utilise
  votre quota. Une installation qui tourne déjà la garde activée.
- La colonne ROLE a quitté la liste : le rôle se lit à l'endroit où est la ligne.
- Une vérification listée pour la première fois plus d'une minute après la réussite de toutes les autres n'est pas
  attendue, sauf si GitHub l'exige.

## 0.30.0, 28 décembre 2026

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

**Les oiseaux vivent dans un grand chêne.** Chaque mission y est une branche, et garde sa place d'un jour à l'autre.

- Dans le nid d'un agent, vous voyez ce qu'il a lancé, et en rouge ce qui a échoué.
- Une mission close laisse une coupe sur le tronc, d'où une nouvelle branche peut pousser.
- `,` ouvre les réglages depuis les oiseaux aussi.

**À savoir :** la première fois, chacun a une nouvelle place parmi les oiseaux.

## 0.28.0, 28 décembre 2026

**Vous changez les réglages pendant que tout tourne.**

- `,` ouvre les réglages de volee. Il n'y a aucun fichier à modifier, et rien à relancer.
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
- Une pastille rouge dit que quelque chose vous attend pendant que vous êtes dans une conversation.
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
