---
title: Confier un travail à un agent
description: Lancer un agent depuis volee, lui parler quand vous voulez, et lui donner l'étape suivante.
---

## En lancer un

1. Dans volee, tapez `espace`, `a`, `w`, l'un après l'autre.
2. Dites ce que vous voulez, avec vos mots. `repository` est le projet où il travaille.
3. Lisez la commande sous **WILL RUN** (ce qui va être lancé). `ctrl+o` la montre en entier.
4. `↵` lance l'agent. Sa conversation s'ouvre dans volee.

volee appelle cela une **mission** : une chose que vous voulez voir faite, et l'agent qui la fait. `tab`
et les flèches changent le reste : son nom, son modèle, son niveau d'effort (combien de temps il
réfléchit).

La première fois dans un projet, votre agent peut demander si vous faites confiance au dossier.
Répondez-lui là.

**Vous n'êtes pas obligé de lancer vos agents ainsi.** Celui que vous ouvrez vous-même dans un terminal
apparaît aussi dans volee. Ce qu'une mission ajoute, c'est une copie séparée, une branche, et une liste
d'étapes.

<!-- PICTURE: the window "new mission", filled, with WILL RUN.
     Recorded screen: screen_tests__launch_100x30. -->

## Écrire une bonne demande

L'agent voit votre projet, mais pas ce que vous avez en tête. Trois choses aident :

- **Ce que vous voulez voir à la fin**, pas seulement ce qu'il faut changer : « le total ne compte plus
  les lignes remboursées, et un test le montre ».
- **Ce à quoi il ne doit pas toucher.**
- **« Fais un commit de ton travail »**, si votre projet a ses propres habitudes là-dessus. Pour volee,
  un travail est fini une fois dans un commit.

## Savoir où il travaille

Dans une copie séparée de votre projet, sur sa propre branche : `mission/` suivi du nom de la mission.
Vos fichiers ne bougent pas, et vous pouvez continuer à travailler.

La copie part de ce qui est **dans un commit** sur votre branche de base, ou de la version en ligne de
cette branche quand elle a des commits que la vôtre n'a pas. Elle n'apporte rien de ceci :

- **Vos changements sans commit.** Faites d'abord un commit si l'agent en a besoin.
- **Les paquets du projet.** `W` (`maj` et `w`) liste les copies, et là, `p` permet à volee de les
  installer dans chaque nouvelle copie. Il montre les commandes exactes, et ne les lance qu'après votre
  accord.
- **Les fichiers que git ignore**, comme `.env.local`. La même fenêtre les propose, un par un.
  [Ce qu'un agent peut alors lire](../start/security.md#ce-quil-lit-et-ce-quil-écrit).

## Lui parler quand vous voulez

**Vous n'avez pas à attendre qu'il vous demande quelque chose.** `↵` ouvre sa conversation, et rien de
ce que vous tapez ne lui parvient. `i` permet d'y écrire, `ctrl+q` arrête d'écrire, et une seconde fois
la ferme.

`w` écrit à l'agent sélectionné sans l'ouvrir. Ce que devient votre message :

| L'agent | Votre message |
| --- | --- |
| Travaille | Il le lit à sa prochaine étape. Rien n'est interrompu |
| Est au repos | Il se remet au travail |
| Attend votre réponse | Votre message attend qu'il l'ait : [répondez d'abord](answer-an-agent.md) |
| S'est arrêté | volee le relance, dans la même conversation |

Un `✉` reste à côté de son nom jusqu'à ce que le message soit arrivé. Si vous partez avant d'envoyer,
votre texte est gardé.

## Donner l'étape suivante

Ce que vous demandez à un agent est une **action** : une ligne dans la liste de sa mission. Quand elle se
termine, la ligne du haut dit `1 to read` (1 à lire), même s'il n'y a rien à fusionner, comme la réponse
à une question. `o` ouvre le résultat, et ce qui pourrait venir ensuite.

- Un chiffre choisit une étape que l'agent propose, `↵` la lance. **Rien de ce qu'il propose ne démarre
  sans vous**, ou sans le lead au-dessus de lui.
- `a` demande autre chose. Pendant que l'agent travaille, `+` sur sa carte montre ses étapes, et là, `a`
  en ajoute une : elle démarre d'elle-même quand l'agent est libre.

C'est le même agent qui continue : il se souvient donc de ce qu'il a fait.

<!-- PICTURE: a result with its next steps. Recorded screen: missions__tests__result_100x30. -->

## Changer son modèle, ou ce qu'il peut faire

Sélectionnez-le, puis `,` et `tab` : son modèle, son niveau d'effort, son mode de permission. volee
attend que l'agent soit au repos, l'arrête, et le relance dans la même conversation. La fenêtre dit
d'abord ce qui serait perdu : des mots tapés dans son invite, un serveur qu'il a laissé tourner.

Claude Code peut alors montrer l'agent deux fois dans `claude agents`, l'ancienne session étant arrêtée.
**Laissez l'ancienne là** : les deux partagent un même dossier, et supprimer l'ancienne peut supprimer ce
dossier.

## Quand le travail est trop gros pour un seul

`espace`, `a`, `m` lance plutôt un **coordinateur** : un agent qui partage le but entre plusieurs autres,
dans un projet ou plus. Chaque projet finit quand même avec une seule branche à lire et à fusionner.
[Mener une mission](run-a-mission.md)

Pour distribuer plusieurs choses sans rapport depuis une seule conversation, [travaillez avec un
lead](work-with-a-lead.md). Vous hésitez ? [Les rôles](roles.md).

**Chaque agent utilise votre quota.** Ceux qui distribuent le travail ont pour consigne de ne pas
dépasser trois à la fois sans votre oui. volee ne le vérifie pas.

<details><summary>volee refuse de le lancer</summary>

La raison est en rouge. D'habitude, c'est que le nom est pris, par un agent, une mission ou une
branche : `tab` prend le nom libre qu'il propose, `↵` lance. Un nom ne sert jamais deux fois, pour que
deux agents ne travaillent jamais dans la même copie.

</details>

<details><summary>Depuis un script, ou un terminal</summary>

```sh
volee launch worker shop-api cart-total "Ne compte plus les lignes remboursées dans le total, avec un test"
volee tell cart-total "Garde l'ancien arrondi"
```

[Toutes les commandes](../../reference/commands.md).

</details>

## Ensuite

Il vous demande quelque chose ? [Répondre à un agent](answer-an-agent.md). Il a fini ?
[Lire son travail et le fusionner](read-and-merge.md).
