---
title: La relecture par IA et l'explication
description: À quoi servent la relecture par IA et l'explication d'un changement, quand chacune démarre, ce qu'elle peut faire, ce qui sort de votre machine, et comment les désactiver.
---

Quand un agent a fini un travail, vous lisez son changement avant de le fusionner. volee peut demander à une
deuxième IA deux sortes d'aide pour cette lecture. **La relecture par IA** cherche des défauts dans le changement.
**L'explication** dit ce que fait le changement et par où commencer. Les deux sont l'avis d'un modèle, et sont
présentées comme tel : aucune ne décide, ne fusionne ni ne bloque quoi que ce soit, et vous lisez toujours le
changement.

Chacune démarre quand vous la demandez, ou d'elle-même chaque fois qu'un agent finit un travail, si vous l'avez
activé. Sur une nouvelle installation, aucune ne démarre d'elle-même.

Les deux sont demandées à une même sorte de session, que cette page appelle la session de relecture : une session
de Claude Code que volee lance de lui-même, à part de l'agent qui a écrit le code.

## En bref

| Quoi | La relecture par IA | L'explication |
| --- | --- | --- |
| Quand elle démarre | Quand vous tapez `r`. D'elle-même sur chaque travail fini seulement si vous avez activé *automatic review* (relecture automatique) | Quand vous tapez `a`. À l'avance seulement si vous avez mis *explanation of a change* (explication d'un changement) sur plus que *only on a key* (seulement sur une touche) |
| Sur une nouvelle installation | Seulement quand vous la demandez | Seulement quand vous la demandez |
| Ce qu'elle peut faire | Lire le changement et les fichiers du dossier de l'agent. Pas de shell, aucun outil qui écrit | La même chose |
| Ce qui sort de votre machine | Le changement, et les fichiers que la session ouvre, vont chez Anthropic par votre compte Claude | La même chose |
| Ce qu'elle utilise | Votre quota Claude | Votre quota Claude. Le temps et les tokens sont annoncés avant votre demande, mais pas quand elle est écrite à l'avance |
| Comment la désactiver | `review = { enabled = false }` dans `config.lua` : aucune relecture, même avec `r` | Laissez le réglage sur *only on a key*, et ne tapez pas `a` |

<!-- film: the explanation with its drawings, then the AI review, in the review window -->

## La relecture par IA

### À quoi elle sert

C'est une deuxième paire d'yeux sur un changement fini, avant les vôtres. Elle cherche les défauts de fonctionnement que le
changement ajoute : du code qui se trompe pour certaines entrées, une vérification qui manque, une
règle des consignes de votre projet que le changement enfreint. Il lui est demandé de ne pas signaler le style, les
noms ou les goûts, ni ce qui était là avant.

Elle peut laisser passer quelque chose, et elle peut se tromper. Ce qu'elle trouve est affiché comme
`an opinion, never a gate` : un avis, jamais une barrière.

### Qui est le relecteur

Ce n'est pas l'agent qui a écrit le code, ni une session que vous voyez dans la liste de vos agents. Pour chaque
relecture, volee lance Claude Code une fois, sans écran (`claude -p`), dans le dossier où l'agent a travaillé, sur
votre propre compte Claude. Cette session reçoit une demande que volee écrit, et s'arrête quand elle a répondu.

- **Son modèle** est celui de vos [règles](../reference/rules.md#review) : `haiku` tant que vous ne le changez pas.
- **Un relecteur lit vite** : un passage sur le changement, six remarques au plus.
- **Un deuxième relecteur lit à fond** quand le risque du changement est élevé : il lit en entier chaque fichier
  modifié, et donne douze remarques au plus. Le nombre de relecteurs est dans les mêmes règles : `reviewers` et
  `high_reviewers`. [Ce qui fait un changement à haut risque](../reference/rules.md).
- **Ses limites :** une relecture à la fois, cinq minutes pour chaque relecteur, et un plafond d'un dollar sur ce
  qu'une session peut utiliser, bien au-dessus de ce qu'utilise une session du petit modèle. Ce sont
  [`review.concurrency` et `review.timeout`](../reference/settings.md#review) ; le plafond n'est pas un réglage.

Ce n'est pas `/code-review` de Claude Code, que vous pouvez toujours lancer vous-même dans une session à vous.

### Quand elle démarre

- **Quand vous demandez.** `r` sur un travail fini, dans l'arbre, dans To review (`R`) ou sur le travail ouvert.
  Dans la fenêtre de relecture (`d`), `r` montre d'abord ce qu'elle utiliserait, et rien ne part avant `↵`.
- **D'elle-même, seulement si vous l'avez activée.** Avec *automatic review* activé, une relecture démarre, et le
  changement est envoyé, dès qu'un agent a fini un travail, c'est-à-dire dès que sa branche a des commits que sa
  base n'a pas. C'est la ligne *automatic review* des réglages (`,`), ou `review = { auto = true }` dans
  `config.lua`.
- **Sur une nouvelle installation, elle est désactivée.** Une installation d'avant la 0.31.0 la garde activée tant que
  vous ne la changez pas.
- **Une fois par commit.** Un commit qui a été relu n'est pas relu à nouveau : ce qui a été trouvé est gardé pour
  lui. Quand l'agent fait un nouveau commit, c'est un nouveau changement à relire.

### Ce qu'elle peut faire, et ce qu'elle ne peut pas

Elle lit. Cela tient à ce que la session reçoit, pas à ce qui lui est demandé :

| Elle ne peut pas | Parce que |
| --- | --- |
| Lancer une commande, ou vos tests | Elle a trois outils, `Read`, `Grep` et `Glob`, et pas de shell |
| Modifier, créer ou supprimer un fichier | Elle n'a aucun outil qui écrit |
| Accéder au réseau, ou appeler un outil d'un serveur MCP | Elle n'a aucun outil réseau, et les outils des serveurs MCP sont refusés |
| Fusionner, approuver ou décider | volee ne fait que garder sa réponse sous forme de remarques. Rien ne les lit pour décider |
| Charger un fichier de réglages écrit par l'agent qu'elle relit | Seuls vos propres réglages de Claude Code sont chargés, et tous les hooks sont désactivés dans cette session |

volee lit lui-même les commits et le diff avec git, et les donne à la session comme des données. La session ne lit
donc pas plus d'historique que les commits du changement.

C'est ainsi depuis la 0.34.0. De la 0.19.0 à la 0.33.0, la session de relecture avait un shell limité à des
commandes git :
[si vous utilisez une version plus ancienne, mettez à jour](../start/security.md#de-la-0190-à-la-0330-mettez-à-jour-si-vous-utilisez-la-relecture-par-ia).

Deux choses sont mesurées et non promises. Que la session ne peut pas lire hors du dossier où elle tourne a été
mesuré sur Claude Code 2.1.358, et aucune option de Claude Code ne le promet. La session reçoit la liste des serveurs
MCP de votre compte, et ne les a pas appelés en deux essais.

### Ce qui sort de votre machine, et ce qu'elle utilise

La session tourne sur votre compte Claude, donc ce qu'elle lit va chez Anthropic, comme pour toute session de
Claude Code. Rien ne vient chez nous : volee n'a pas de serveur.

- **La demande de volee**, avec les commits du changement et son diff.
- **Les consignes de votre projet** : le `CLAUDE.md` et le `AGENTS.md` à la racine de la branche de base, et les
  fichiers qu'ils nomment avec `@`.
- **Chaque fichier que la session ouvre** dans le dossier de l'agent, pour lire autour de ce qui a changé.
- **Vos propres réglages et consignes de Claude Code**, que chacune de vos sessions charge.

Elle utilise votre quota Claude. Un changement trop gros pour une seule demande n'est pas envoyé en entier : la
réponse nomme les fichiers laissés de côté.

### Où sont ses remarques

Chaque remarque tient sur une ligne : un fichier et un numéro de ligne, `important` ou `nit` (un détail), ce qui ne
va pas et la correction en quelques mots. volee vérifie chaque endroit dans le commit.

- **Sur le travail ouvert** (`o` sur un travail fini), sous `AI REVIEW · an opinion, never a gate`, avec le modèle
  qui a répondu. Là où vous fusionnez, une ligne dit combien de choses la relecture a trouvées.
- **Dans la fenêtre de relecture**, sur `r`.
- **Depuis un terminal**, `volee review <agent> --explain --with-review` demande la relecture dans la même session que
  l'explication.

La ligne de la relecture dit où elle en est : `not asked yet (r asks)`, `running…`, `found nothing`,
`skipped by the rules`, `failed (r asks again)`, ou `switched off (review.enabled in config.lua)`. Quand rien n'est
trouvé, elle dit ce qui a été lu.

Ce que vous faites d'une remarque vous revient : lisez la ligne qu'elle nomme, écrivez-y une remarque à vous (`c`
dans la fenêtre de relecture) et envoyez vos remarques dans
[une demande de correction](read-and-merge.md#demander-une-correction), ou laissez-la. volee n'envoie pas la
relecture par IA à l'agent, et rien n'attend une réponse à une remarque de l'IA.

### La désactiver

| Vous voulez | Faites ceci |
| --- | --- |
| Aucune relecture sans taper `r` | Rien sur une nouvelle installation. Sinon désactivez *automatic review* dans les réglages (`,`), ou `review = { auto = false }` |
| Aucune relecture, même avec `r` | `review = { enabled = false }` dans [`config.lua`](../reference/settings.md#review) |
| Aucune relecture pour un projet | `reviewers = 0` dans [ses règles](../reference/rules.md#review). La ligne dit alors `skipped by the rules` |

## L'explication d'un changement

Elle présente un changement avant que vous lisiez son diff : ce qui change, pourquoi, cinq endroits au plus à regarder
d'abord, ce qui n'y est pas. Quand cela aide, elle ajoute un chemin à travers le code.

### Ce que volee dessine, et ce que l'IA écrit

L'explication a trois parties, et `h` `l` passent de l'une à l'autre.

| Partie | Qui la fait | À partir de quoi |
| --- | --- | --- |
| Le texte : `WHAT CHANGES`, `WHY`, `LOOK AT FIRST`, `NOT IN IT` | L'IA | Le changement, et les fichiers qu'elle ouvre |
| Les parties touchées : une boîte pour chaque partie de votre projet que le changement touche, et les liens entre elles | volee, sans aucun modèle | git, et les fichiers qui décrivent votre projet, comme un `package.json` |
| Le flux : un chemin à travers le code, étape par étape | L'IA | La même chose que le texte |

volee vérifie ce qu'il peut de ce que l'IA a écrit. Chaque endroit à regarder doit être un fichier et une ligne de
ce commit. Chaque étape du chemin doit avoir son nom sur cette ligne exacte : une étape introuvable est gardée,
dessinée en pointillé et comptée, comme dans `7 of 8 links found`. Un chemin dont toutes les étapes existent peut
quand même oublier celle qui compte.

Dans les parties touchées, aucun fichier du changement n'est laissé de côté : ceux qui ne sont dans aucune partie
ont une boîte à eux.

### Quand elle est écrite

- **Quand vous demandez.** `a` dans To review ou dans la fenêtre de relecture. Le premier écran propose trois
  demandes : l'explication et la relecture en un seul passage, l'explication seule, la relecture seule. Chacune dit
  les secondes à attendre, puis les tokens qu'elle lit et qu'elle écrit, mesurés sur votre propre machine dès
  que quelques-unes y ont tourné. Rien ne part avant `↵`. `ctrl+x` arrête une écriture.
- **À l'avance, seulement si vous l'avez choisi.** La ligne *explanation of a change* des réglages a trois
  valeurs : *only on a key*, quand le travail touche plusieurs parties, ou toujours. Avec les deux dernières, le changement
  est envoyé quand le travail est fini, et rien ne vous est demandé à ce moment-là. C'est
  [`review.explain`](../reference/settings.md#review) dans `config.lua`, et `on_a_key` tant que vous ne le changez
  pas. À l'avance, elle partage une seule session avec la relecture automatique : jamais deux sessions pour un
  commit.
- **Depuis un terminal.** `volee review <agent> --explain` ; `--price` dit ce qu'elle utiliserait, et ne demande rien.
- **Pas au-dessus de 250 Ko de diff.** Rien n'est alors demandé, et volee le dit.

Vous seul demandez ou changez ce réglage, et vous seul arrêtez une écriture. Un agent peut lire une explication
déjà écrite.

### Sa langue

Elle est écrite dans la langue de l'IA : celle que vous avez choisie au premier démarrage, ou une supposition,
présentée comme telle. La ligne *language of the AI* (langue de l'IA) des réglages (`,`) la change, de même que
[`volee language`](../reference/commands.md#la-langue-de-lia). Les noms du code ne sont jamais traduits.

Quand la réponse est revenue dans une autre langue, l'explication le dit : vos propres consignes de Claude Code
peuvent l'emporter sur la demande de volee. Les écrans de volee restent en anglais.

### Ce qu'elle envoie, ce qui est gardé

C'est la même session que la relecture, avec les mêmes outils et les mêmes limites : ce qui sort de votre machine
est [la même chose](#ce-qui-sort-de-votre-machine-et-ce-quelle-utilise).

Une explication est gardée pour le commit pour lequel elle a été écrite, dans un fichier à côté de la base de
données de volee. L'ouvrir à nouveau ne demande rien et n'utilise rien. Après un commit de plus, elle est encore
affichée, présentée comme celle de l'ancien commit, jusqu'à ce que vous demandiez à nouveau. Une fois écrite, elle
dit ce qu'elle a vraiment utilisé et quel modèle a répondu.

### Elle explique, elle ne prouve rien

Le texte est l'avis d'un modèle. Il n'a lancé ni le code ni les tests. Servez-vous-en pour savoir par où commencer,
puis [lisez le changement](read-and-merge.md).

## Limites connues de la 0.34.0

volee est [en bêta](../start/what-volee-is.md#volee-est-en-bêta), et ceci est connu :

- Dans le dessin des parties, le mot d'une flèche peut être coupé, et une partie qui n'est pas touchée mais dépend
  d'une partie touchée n'est pas dessinée.
- En français, une ligne d'une explication peut commencer par `:`, et les noms du code gardent leurs apostrophes
  inversées dans le texte qu'une session a écrit.
- `u` reprend la dernière réponse dans To review, et choisit une ou deux colonnes dans la fenêtre de relecture.
- Que la session de relecture ne lit rien hors de son dossier est mesuré, pas promis : voir
  [plus haut](#ce-quelle-peut-faire-et-ce-quelle-ne-peut-pas).
