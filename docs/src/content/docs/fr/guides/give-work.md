---
title: Confier un travail à un agent
description: Lancer un agent depuis volee, lui parler quand vous voulez et lui demander la suite.
---

## Lancer un agent

Avec un [lead](work-with-a-lead.md), un agent qui parle avec vous et suit tout, vous pouvez lui dire ce
que vous voulez : il lance l'agent, dans une mission à lui. Vous-même, avec ou sans lead :

1. Dans volee, tapez `espace`, `a`, `w`, l'un après l'autre.
2. Dites ce que vous voulez, avec vos mots. `repository` est le projet où il travaille.
3. Lisez la commande sous **WILL RUN** (ce qui va être lancé). `ctrl+o` la montre en entier.
4. Lancez l'agent avec `↵`. Sa conversation s'ouvre dans volee.

volee appelle cela une **mission** : un objectif, et l'agent qui y travaille. `tab`
et les flèches changent le reste : son nom, son modèle, son niveau d'effort (le temps qu'il passe à
réfléchir).

**La tâche est encore floue ?** Cochez `questions`. L'agent vous pose d'abord ses questions, chacune avec la
réponse qu'il conseille, puis il travaille.

La fenêtre peut ajouter une ligne avant le lancement : les agents déjà au travail quand celui-ci en fait plus de
trois, ou un fichier que la tâche d'un autre agent cite aussi. Elle le dit et ne refuse rien.
[Les bonnes pratiques](good-practice.md#pas-trop-dagents-à-la-fois)

Quand une mission ouverte a le même sujet, ou l'a peut-être, la fenêtre le dit à la place de la commande, et vous
choisissez. [Un sujet, une mission](run-a-mission.md#un-sujet-une-mission)

La première fois dans un projet, votre agent peut demander si vous faites confiance au dossier.
Répondez-lui dans sa conversation. S'il ne démarre pas et que la raison est *Workspace not trusted* (dossier non approuvé),
tapez `claude` une fois dans ce projet, choisissez *Yes, I trust this folder* (oui, je fais confiance à ce dossier), puis relancez.

**Vous n'êtes pas obligé de lancer vos agents ainsi.** Celui que vous ouvrez vous-même dans un terminal
apparaît aussi dans volee. Une mission apporte en plus une copie séparée, une branche et une liste
d'actions.

![Le menu s'ouvre avec espace, puis a et w. Dans la fenêtre d'une nouvelle mission, une phrase est tapée : Show the empty state. Le nom show-empty-state vient tout seul. Après Entrée, une nouvelle carte est dans l'arbre.](../../../../../public/films/launch.webp)
*volee tire le nom de vos mots. La démo ne lance rien, et le dit : en vrai, la conversation de l'agent s'ouvre.*

## Écrire une bonne demande

L'agent voit votre projet, mais pas ce que vous avez en tête. Trois choses l'aident :

- **Ce que vous voulez voir à la fin**, pas seulement ce qu'il faut changer : « le total ne compte plus
  les lignes remboursées, et un test le montre ».
- **Ce à quoi il ne doit pas toucher.**
- **« Fais un commit de ton travail »**, si les consignes de votre projet disent aux agents de ne pas en
  faire. Pour volee, un travail n'est fini qu'une fois dans un commit.

## Savoir où il travaille

L'agent travaille dans une copie séparée de votre projet, sur sa propre branche : `mission/`, suivi du nom
de la mission. Vos fichiers ne bougent pas, et vous pouvez continuer à travailler.

La copie part de ce qui est **dans un commit** sur votre branche de base, ou de la version en ligne de
cette branche si elle a des commits que la vôtre n'a pas. Le reste n'y arrive pas tout seul :

- **Vos changements sans commit.** Si l'agent en a besoin, faites d'abord un commit.
- **Les paquets du projet.** `W` (`maj` et `w`) liste les copies. Là, `p` permet à volee d'installer les
  paquets dans chaque nouvelle copie. Il montre les commandes exactes et ne les lance qu'avec votre
  accord.
- **Les fichiers que git ignore**, comme `.env.local`. La même fenêtre les propose, un par un. **Il y a une
  exception : ceux que votre projet liste dans un fichier nommé `.worktreeinclude` sont copiés sans que volee
  vous le demande.** [Ce qu'un agent peut alors lire](../start/security.md#ce-quil-lit-et-ce-quil-écrit).

## Lui parler quand vous voulez

**Vous n'avez pas à attendre qu'il vous demande quelque chose.** `↵` ouvre sa conversation, et rien de
ce que vous tapez ne lui parvient. Tapez `i` pour lui écrire et `ctrl+q` pour cesser d'écrire. Un second
`ctrl+q` ferme la conversation.

![Dans l'arbre, l'agent install-guide a fini. Entrée ouvre sa conversation, en lecture : son changement du README et son compte rendu. La touche i fait passer la ligne du bas de NORMAL à INSERT, et la phrase Which file did you change? (quel fichier as-tu changé ?) est tapée, puis envoyée avec Entrée. L'agent répond : seulement README.md, à la ligne 7. Ctrl+q une fois ramène à NORMAL, une fois de plus à l'arbre.](../../../../../public/films/talk.webp)
*L'agent avait fini : une question suffit à le remettre au travail. L'attente de la réponse, deux secondes, est coupée. C'est un vrai agent, dans un projet d'essai.*

`w` écrit à l'agent sélectionné sans l'ouvrir. Voici ce que devient votre message :

| L'agent | Votre message |
| --- | --- |
| Travaille | Il le lit à sa prochaine étape. Rien n'est interrompu |
| Est au repos | Il se remet au travail |
| Attend votre réponse | Votre message attend que vous ayez répondu : [répondez d'abord](answer-an-agent.md) |
| Est arrêté | volee le relance, dans la même conversation |

Un `✉` reste à côté de son nom jusqu'à ce que le message soit arrivé. Si vous fermez la fenêtre avant
d'envoyer, votre texte est gardé.

## Voir ce qu'il fait tourner

Un agent lance des choses : une commande, des tests, un sous-agent. Chacune est sous sa carte, trois lignes au
plus, avec son nom et depuis quand. Ce qui est terminé disparaît. Un échec reste, en rouge, jusqu'à ce que l'agent
lance autre chose ou finisse son tour.

`O` (`maj` et `o`) les ouvre pour l'agent sélectionné : ce qui a échoué, ce qui tourne, puis ce qui est terminé.
Pour celle que vous choisissez, la fenêtre donne la commande entière, où elle en est en mots simples, par exemple
*failed, exit 2* (échec, code 2), quand elle a écrit pour la dernière fois, et ce qu'elle écrit, au fur et à
mesure. `tab` passe à la suivante, `o` à la conversation de l'agent, et `esc` revient.

volee dit quand une commande a écrit pour la dernière fois. Il ne dit jamais qu'une commande est figée : c'est à
vous d'en juger.

![Sur l'agent refunds-api, O ouvre ce qu'il a lancé : cinq choses, et d'abord une vérification du code qui a échoué. Dessous, sa commande, en échec avec le code 2, et les dernières lignes qu'elle a écrites. Tab passe à la suivante, qui tourne depuis 40 minutes. Échap revient à l'arbre.](../../../../../public/films/launched.webp)
*Ce qui a échoué vient d'abord, puis ce qui tourne. volee dit quand une commande a écrit pour la dernière fois, pas si elle est figée.*

## Demander la suite

Ce que vous demandez à un agent est une **action** : une ligne dans la liste de sa mission. Quand elle est
faite, son résultat est dans To review (`R`), même s'il n'y a rien à fusionner, par exemple quand
vous aviez posé une question. `o` ouvre le résultat et ce qui pourrait venir ensuite.

- Choisissez avec son chiffre une action que l'agent propose, et lancez-la avec `↵`. **Rien de ce qu'il
  propose ne démarre tout seul** : c'est vous qui choisissez, ou l'agent qui le dirige.
- Demandez autre chose avec `a`. Pendant que l'agent travaille, `+` sur sa carte montre ses actions, et
  `a` en ajoute une : elle démarre d'elle-même quand l'agent est libre.

C'est le même agent qui continue : il se souvient donc de ce qu'il a fait.

<!-- PICTURE: a result with its next steps. Recorded screen: missions__tests__result_100x30. -->

## Changer son modèle, ou ce qu'il peut faire

Sélectionnez l'agent, puis tapez `S` (`maj` et `s`) : vous pouvez changer son modèle, son niveau d'effort et son
mode d'autorisation. `←` et `→` choisissent, et rien ne change avant `↵`. volee attend que l'agent soit au repos,
l'arrête, puis le relance dans la même conversation. La fenêtre dit d'abord ce que vous perdriez : du texte tapé et pas envoyé, un serveur que
l'agent a laissé tourner et qui serait arrêté. Les fichiers temporaires de sa session sont gardés : quand il y en
a, la fenêtre dit combien et où.

Claude Code peut ensuite montrer l'agent deux fois dans `claude agents` : la session en cours et l'ancienne, arrêtée.
**Ne supprimez pas l'ancienne** : les deux partagent un même dossier, qui pourrait partir avec elle.

## Quand le travail est trop gros pour un seul agent

Dites-le à votre lead si vous en avez un, ou tapez `espace`, `a`, `m` : les deux lancent un **coordinateur**, un
agent qui mène une mission. Il répartit l'objectif entre plusieurs autres, dans un ou plusieurs projets. Vous n'avez toujours qu'une seule branche à lire et à fusionner par projet.
[Mener une mission](run-a-mission.md)

Pour confier plusieurs tâches sans rapport depuis une seule conversation, [travaillez avec un
lead](work-with-a-lead.md). Vous hésitez ? [Qui est qui](roles.md).

**Chaque agent utilise votre quota.** On demande à ceux qui distribuent le travail de ne pas dépasser
trois agents à la fois sans votre accord, mais volee ne le vérifie pas.

**Le travail a commencé petit, et il a grandi ?** Une mission qui reçoit un deuxième agent peut recevoir [un
coordinateur plus tard](good-practice.md#un-coordinateur-quand-la-mission-grandit), au-dessus des agents déjà là.

<details><summary>volee refuse de le lancer</summary>

La raison est écrite en rouge. Le plus souvent, le nom est déjà pris, par un agent, une mission ou une
branche : `tab` prend le nom libre qu'il propose, `↵` lance. Un nom ne sert jamais deux fois, pour que
deux agents ne travaillent jamais dans la même copie.

</details>

<details><summary>Depuis un script, ou un terminal</summary>

```sh
volee launch worker shop-api cart-total \
  "Ne compte plus les lignes remboursées"
volee tell cart-total "Garde l'ancien arrondi"
```

[Toutes les commandes](../reference/commands.md).

</details>

## Ensuite

Il vous demande quelque chose ? [Répondre à un agent](answer-an-agent.md). Il a fini ?
[Lire un travail et le fusionner](read-and-merge.md).
