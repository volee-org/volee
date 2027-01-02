---
title: Travailler avec un lead, du souhait à la fusion
description: Une journée avec un lead, de ce que vous demandez à ce que vous fusionnez, qui fait quoi à chaque moment, et pourquoi le travail est réparti entre plusieurs agents.
---

Un **lead** est un agent qui parle avec vous et suit tout : il en lance d'autres pour vous, suit leur travail et
vous tient au courant. C'est un agent comme les autres, la même session Claude Code : seul son rôle change. Vous dites ce que vous voulez ; il distribue le travail ; vous lisez et vous fusionnez. Cette page suit un
travail de sa première phrase à sa fin, puis dit qui fait quoi, pourquoi le travail est réparti, et quand ne pas le
faire.

Un lead est un choix. Vous pouvez utiliser volee sans lead : [quand ne pas répartir le travail](#quand-ne-pas-répartir-le-travail) fait
autant partie de cette page que le reste, et [Qui est qui](roles.md) montre chaque rôle à l'écran.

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

## Du souhait à la fusion

Un travail, suivi de sa première phrase à sa fin. C'est le même monde inventé que dans
[Qui est qui](roles.md) : un projet nommé `shop`, sa documentation dans un deuxième projet, `shop-docs`, et un lead
nommé `lead-shop`.

### 1. Vous dites ce que vous voulez

Parlez au lead comme à quelqu'un qui mène une équipe. `↵` sur sa carte ouvre sa conversation, `i` vous permet
d'écrire. Par exemple :

> Les liens des guides ne marchent plus, dans la boutique et dans sa documentation. Fais-les corriger.

Vous ne donnez ni commande, ni nom, ni plan. Quand il lui manque quelque chose pour décider, il vous le demande,
avec des choix à cocher.

### 2. Le lead choisit, écrit la tâche et lance

Tout travail entre dans une **mission** : un nom, un objectif, une branche, et la liste de ce qu'il y a à faire.
Une mission n'est pas un agent : elle a des agents. Le lead regarde d'abord les missions ouvertes : quand l'une couvre déjà le sujet, c'est à elle
qu'il confie la demande. Sinon il en ouvre une, sous l'une de deux formes :

- **Un agent, dans un projet.** Le lead lance un **worker**, un agent qui fait une tâche dans un projet.
- **Plusieurs agents, ou plusieurs projets.** Le lead lance un **coordinateur**, un agent qui mène une mission : il
  découpe l'objectif, donne chaque partie à un worker, et les suit jusqu'au bout.

Ici l'objectif touche deux projets, donc le lead ouvre la mission `links` avec un coordinateur. Il écrit l'objectif
pour qu'il se suffise à lui-même : les agents sous ses ordres ne voient pas votre conversation avec le lead.

C'est la même mission que celle que vous ouvrez vous-même avec `espace`, `a`, `w` ou `espace`, `a`, `m`, et vous
pouvez toujours en ouvrir une ainsi sous votre lead. Le lead ouvre des missions et lance des agents sans vous
le demander d'abord.

### 3. volee prépare le lieu de travail pour la mission

Cette partie, c'est volee qui la fait. volee est un programme aux règles fixes, pas un agent, et aucune IA n'y prend
part :

- **Une branche pour la mission dans chaque projet**, ici `mission/links`.
- **Une copie du projet pour chaque worker**, pour que deux agents n'écrivent jamais dans le même dossier. Le
  premier worker d'un projet travaille directement sur la branche de la mission. Chacun des autres a un dossier à
  lui, et livre dans cette branche.
- **Les outils du projet**, si vous l'avez accepté : dans une nouvelle copie, volee peut lancer les commandes qui
  installent ce dont le projet a besoin, avant que l'agent démarre. Il lance exactement les commandes auxquelles
  vous avez dit oui, et rien que vous n'ayez vu. [Préparer les copies](../reference/commands.md#préparer-les-copies)

Le coordinateur donne ensuite sa partie à chaque worker, et dit quels fichiers sont les siens et lesquels sont à un
autre.

<!-- SCREEN 2: the tree once launched. Marks: (1) lead-shop on top; (2) the mission links; (3) its coordinator;
     (4) the worker in shop; (5) the worker in shop-docs, both at work. -->

### 4. Les workers travaillent, et leurs questions remontent

Chaque worker connaît sa tâche et rien d'autre. Il écrit, teste ce qu'il touche, fait ses commits, et finit par un
court compte rendu : ce qu'il a fait, ce qu'il a vérifié, ce qu'il n'a pas vérifié.

- **Une question technique** va au coordinateur de sa mission, par message.
- **Un compte rendu** va à l'agent du dessus : d'un worker au coordinateur, du coordinateur au lead. volee le
  transmet, et réveille celui du dessus s'il se repose.
- **Une autorisation**, par exemple pour lancer une commande, vient à vous. Aucun agent n'autorise jamais une
  commande pour un autre, pas même un lead.
- **Une question pour vous** vient à vous aussi, sauf si vous laissez le lead y répondre : voir
  [plus bas](#le-laisser-répondre-aux-questions-pour-vous).

<!-- SCREEN 3: the same tree, one worker in red, waiting for a permission. Marks: (1) the red card; (2) the line at
     the top that counts who waits for you; (3) lead-shop, which is not asked. -->

### 5. Le lead suit, et vous apporte ce qui vous revient

Le lead ne lit pas chaque ligne qu'écrivent les workers. Il lit leurs comptes rendus, de quelques lignes chacun, et
peut ainsi garder en tête l'ensemble de votre travail. Il répond à ce qu'il peut, donne l'étape suivante, et vous
dit ce qui a été fait et ce qu'il propose. Ce que vous seul pouvez décider vous arrive comme une question, avec des
choix.

Pendant ce temps, vous pouvez lui parler d'autre chose : ce n'est pas lui qui code.

<!-- SCREEN 4: a question of a worker, and who answered it. Marks: (1) the question; (2) the word that says who
     answered. -->

### 6. Vous lisez, vous laissez une remarque, vous fusionnez

Quel que soit le nombre d'agents, une mission crée une seule branche par projet. Ici il y a deux changements à
lire : un dans `shop`, un dans `shop-docs`. Vous [lisez chacun](read-and-merge.md), vous écrivez une remarque sur
une ligne si quelque chose ne va pas, et vous fusionnez.

Ou vous demandez au lead de le faire : « fusionne la mission links ». Il ne fusionne que si vous le demandez, et
volee refuse sa fusion quand les derniers tests ont échoué.

<!-- SCREEN 5: To review, the finished mission. Marks: (1) the change of shop; (2) the change of shop-docs; (3) the
     keys to read and to merge. -->

### 7. Le lead propose de clore

Quand tout est fusionné, le lead vous demande s'il faut clore la mission. Avec votre accord, volee la clôt et dit
d'abord ce qui s'arrête, ce qui part et ce qui reste. [Ranger](tidy-up.md) Rien ne se clôt sans votre accord, sauf si
vous avez choisi dans les réglages que volee clôt les missions finies.

<!-- SCREEN 6: the question of the lead, Close the mission?, held for the person. Marks: (1) the question; (2) its
     choices. -->

Ce que donne une telle journée à l'écran, avec un seul agent : [le film d'un travail, de sa phrase à sa fusion](../start/first-steps.md#tout-le-chemin-en-un-film).

## Qui fait quoi

Les lignes sont les moments d'un travail. La mission elle-même ne fait rien : c'est un objectif, une branche et une
liste. « volee » est le programme : ce qu'il fait, aucune IA ne le fait.

| Moment | Vous | Le lead (un agent) | Le coordinateur de la mission (un agent) | Les workers (des agents) |
| --- | --- | --- | --- | --- |
| Décider l'objectif | Vous le dites, avec vos mots | Demande ce qui lui manque, et écrit un objectif qui se suffit à lui-même | Le découpe en parties, une pour chaque worker | Reçoivent une partie chacun |
| Préparer le lieu de travail | Vous acceptez une fois les commandes qui préparent une copie | Rien | Dit quels fichiers sont à qui. Avant cela volee, qui n'est pas un agent, crée la branche de la mission et une copie pour chaque worker, et lance les commandes que vous avez acceptées | Démarrent dans une copie qui est prête |
| Écrire du code | Si vous voulez | Non : il lui est dit de ne pas le faire, et il démarre sans ses outils d'édition | Non : il lui est dit de ne pas le faire | Oui |
| Tester | Si vous voulez | Non | Vérifie le travail quand un compte rendu arrive | Testent ce qu'ils touchent, puis lancent tous les tests une fois tous les commits faits. volee lit le résultat |
| Suivre | L'arbre montre qui travaille pour qui | Lit les comptes rendus de ses missions | Lit les comptes rendus de ses workers. volee transmet chaque compte rendu | Finissent chaque tour par un compte rendu |
| Répondre à une question | Oui, toujours | Seulement si vous l'avez activé, et seulement pour les agents sous ses ordres | Répond aux questions techniques de ses workers, et tranche quand deux d'entre eux veulent le même fichier | Demandent |
| Autoriser une commande | Vous seul | Jamais | Jamais | Jamais |
| Lire le travail | Oui | D'après les comptes rendus | Le vérifie. [Une relecture par IA](ai-review.md) si vous en demandez une | Non |
| Fusionner | Oui | Seulement quand vous le demandez. volee refuse quand les derniers tests ont échoué | Jamais | Livrent dans la branche de la mission, jamais dans votre branche principale |
| Clore la mission | Oui | Seulement avec votre accord | Jamais, même si un autre agent le demande | Jamais |

Il y a trois sortes de lignes dans ce tableau, et elles n'ont pas la même force :

- **Ce que volee fait ou refuse** tient quoi que veuille un agent : la branche, les copies, qui peut répondre à une
  question, la fusion refusée.
- **Ce qui est dit à un agent** est une consigne que volee écrit à son démarrage : ne pas coder, demander avant de
  fusionner. Un agent la suit le plus souvent, et volee ne le vérifie pas.
- **Ce que vous seul faites** : autoriser une commande, et donner votre accord quand quelque chose peut se perdre.

[Ce qu'un lead peut faire à votre place](#ce-quun-lead-peut-faire-à-votre-place) donne chaque droit, un par un.
[Qui fait quoi](who-does-what.md) dit la même chose pour volee et vos agents sans lead.

## Pourquoi séparer le travail

### Ce qu'est un contexte

Un agent garde en tête tout ce qu'il a lu et fait depuis le début de sa conversation : vos mots, les fichiers qu'il
a ouverts, la sortie de chaque commande. C'est son **contexte**. Trois choses sont vraies à son sujet :

- **Il se remplit.** Il a une taille, et un long travail l'atteint.
- **Il est renvoyé à chaque tour.** Toute la conversation repart vers le modèle chaque fois que l'agent agit, donc
  le prix d'un tour suit la taille de la conversation.
- **Long, il est résumé.** Claude Code compacte de lui-même une conversation avant que son contexte soit plein : ce
  qui a été dit il y a une heure est alors un résumé, pas les mots.

Pour ses propres sessions, Claude Code dit les deux premiers points dans [ce qu'elles coûtent](https://code.claude.com/docs/en/costs).
Pour en savoir plus, ses [bonnes pratiques](https://code.claude.com/docs/en/best-practices).

### Un agent qui garde tout, ou le même travail réparti

| Quoi | Un seul agent fait tout | Le travail est réparti |
| --- | --- | --- |
| Ce qu'un worker garde en tête | Votre souhait, les deux projets, chaque fichier lu, chaque test lancé, chaque impasse | Sa tâche dans un projet |
| Ce que le coordinateur garde en tête | | La mission : les parties, qui a laquelle, ce qui est livré |
| Ce que le lead garde en tête | | L'ensemble de votre travail, d'après des comptes rendus de quelques lignes |
| À qui vous parlez | À un agent au milieu de son travail | À un lead qui ne code pas |

### Ce que cela apporte

- **Des têtes claires.** Chaque agent ne garde que ce dont sa tâche a besoin.
- **Du travail côte à côte.** Deux workers avancent en même temps, chacun dans sa copie.
- **Une erreur reste là où elle a été faite.** Elle est dans une copie, sur une branche, et vos propres fichiers ne
  bougent pas.
- **Quelqu'un lit le travail sans l'avoir écrit.** Le coordinateur vérifie ce qu'un worker rapporte, avant vous.
- **Un lead libre de vous répondre** pendant que les autres travaillent.

### Ce que cela coûte

Aussi vrai que le reste :

- **Plus de sessions sur votre quota.** Un lead, un coordinateur et deux workers, ce sont quatre conversations, pas
  une.
- **Le temps de confier le travail.** Chaque tâche doit être écrite pour se suffire à elle-même, et chaque compte rendu
  lu. Un message qui réveille un agent au repos a un prix aussi :
  [Comment nous avons mesuré](../project/how-we-measured.md) donne ce qui a été compté, sur une
  machine.
- **Une tâche mal comprise** est mal faite de bonne foi : le worker n'a vu que sa tâche.

Aucun chiffre ici ne dit que répartir coûte moins ou plus qu'un seul agent : cette comparaison n'a pas été faite.

## Quand ne pas répartir le travail

- **Une petite tâche.** Une phrase, un fichier, dix minutes : un seul agent vaut mieux. La confier prendrait
  plus de temps que de la faire.
- **Un travail que vous voulez suivre ligne à ligne.** Parlez à l'agent qui le fait.
- **Une journée avec une seule chose à faire.** Un lead est utile quand il y a plus de choses à suivre que vous ne le pouvez.
- **Un quota serré.** Chaque agent de plus est une conversation de plus.

Un agent sans lead reste une façon à part entière d'utiliser volee, et bien des journées ne demandent rien d'autre. Il en
va de même pour [une mission, sans lead](run-a-mission.md#une-mission-sans-lead) :
[confiez un travail à un agent](give-work.md), ou lancez vos agents comme aujourd'hui et laissez volee montrer qui
attend. [Votre façon de travailler](your-way.md)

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

![Un deuxième lead, night, vient d'être lancé. Une rangée d'onglets est au-dessus de l'arbre : lead, night, on their own (les sessions seules). L'arbre montre night seul. Le crochet ouvrant montre le premier lead avec ses missions, le crochet fermant revient à night, et le crochet fermant encore une fois montre les agents seuls.](../../../../../public/films/lead-tabs.webp)
*Un lead à la fois. Chaque onglet dit qui attend sous lui.*

**Un lead qui travaille des jours durant devient lourd.** Sa conversation s'allonge, et chaque tour coûte plus cher. volee
peut lui ouvrir [une conversation neuve](good-practice.md#un-lead-devenu-lourd), avec ses notes, si vous le
choisissez.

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
vérifie pas que vous l'avez demandé : un lead pourrait donc fusionner sans que vous l'ayez demandé. volee note qui a
fusionné.

**N'importe quel agent peut en lancer un autre**, et cela dépense votre quota. Aucun réglage ne l'empêche
aujourd'hui. On demande à un lead de ne pas dépasser trois agents à la fois sans votre accord, mais volee ne
le vérifie pas.

Les limites du lead ne s'appliquent pas à vous : volee vous laisse fusionner même si des tests ont échoué
et vous le signale. Il ne vous montre pas les [vérifications de votre hébergeur de
code](../reference/code-hosts.md). Une règle vaut pour vous deux : un projet qui est chez un hébergeur de
code se fusionne [par une pull request ouverte](read-and-merge.md#fusionner).

## Le laisser répondre aux questions pour vous

C'est désactivé au départ. Ouvrez les réglages avec `,` et activez *the lead answers for me* (le lead répond
pour moi). volee vous demande de confirmer avec `y`.

**Son accord vaut alors le vôtre**, même pour publier. Il ne répond jamais à une demande d'autorisation. Vous
pouvez toujours répondre avant lui. S'il ne dit rien pendant deux minutes, volee vous appelle.

Tant que c'est activé, la ligne du haut dit `the lead answers for you` (le lead répond pour vous), avec la touche
pour reprendre la main. Claude Code peut encore vous demander votre accord avant une fusion : les réglages le disent, et `volee doctor`
aussi.

Sa consigne est de vous laisser toute question où l'on risque de perdre quelque chose, comme une
suppression. volee ne peut pas non plus le vérifier : une question est un texte libre.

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
