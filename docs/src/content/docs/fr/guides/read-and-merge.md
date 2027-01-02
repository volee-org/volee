---
title: Lire un travail et le fusionner
description: Lire ce qu'un agent a fait comme on lit une pull request, lui demander une correction s'il le faut, et le fusionner.
---

## Ouvrir un travail fini

La ligne du haut dit `✓ 1 to review` (1 à relire). Un travail fini ne fait attendre personne : il a donc sa
propre fenêtre, à part de Messages, où les agents attendent votre réponse.

- `R` (c'est-à-dire `maj` et `r`) ouvre **To review** (à relire), depuis l'arbre, la liste ou une autre
  fenêtre. Chaque travail fini y tient sur une ligne, et `↑` et `↓` passent de l'un à l'autre.
- Dans l'arbre, sélectionnez la carte dont le cadre dit `✓ finished` (fini) et tapez `o`. Si l'agent est seul
  dans sa mission, son résultat vient d'abord, avec [ce qui pourrait venir
  ensuite](give-work.md#demander-la-suite).

Il y a quelque chose à fusionner quand l'agent a fait un commit et fini son tour. Ce travail reste là jusqu'à
ce que vous le fusionniez, l'approuviez ou disiez que vous l'avez vu, même quand la session de l'agent est
terminée. Un résultat sans commit, comme la réponse à une question, est seulement à lire.

![To review s'ouvre avec R. La fenêtre montre trois travaux finis et le premier, docs-fix, en trois parties : ce qui était demandé, ce que l'agent dit avoir fait, et ce que volee a vérifié lui-même. Échap revient à l'arbre.](../../../../../public/films/to-review.webp)
*Une seule fenêtre pour le travail fini. `DONE` est la parole de l'agent, `TO KNOW` ce que volee a vérifié lui-même.*

## Savoir ce qu'est ce travail

À côté de la liste, To review dit ce qu'est le travail sous le curseur, en trois parties. Chacune dit de qui
vient ce qu'elle affirme :

| Partie | Ce qu'elle contient | Qui le dit |
| --- | --- | --- |
| **Asked** (demandé) | La première phrase de la demande, telle qu'elle a été écrite. `v` la montre en entier | Celui qui l'a écrite : *you, your words* (vous, vos mots) seulement quand volee peut prouver que vous l'avez tapée. Sinon il nomme l'agent, ou dit *volee cannot tell who wrote it* (volee ne sait pas qui l'a écrite) |
| **Done** (fait) | Ce que l'agent a dit dans son dernier compte rendu | L'agent. C'est *its word, not a proof* (sa parole, pas une preuve) |
| **To know** (à savoir) | Si la vérification du projet a réussi sur ce résultat précis, la taille du changement, ce que vous en avez déjà lu, le fichier par lequel commencer | volee, qui l'a vérifié lui-même. Aucune IA n'écrit cette partie |

Dessous, une ligne de touches dit ce que vous pouvez faire : `↵` lit le changement, `m` fusionne, `f` demande
une correction, `z` le garde pour plus tard, `x` dit que vous l'avez vu, `o` ouvre la conversation de l'agent.

**Seen** (vu, avec `x`) range le travail : il quitte la liste et les compteurs, et rien n'est envoyé à
personne. Son dossier reste dans Worktrees, et un commit de plus ramène le travail.

**La vérification** est une commande de votre projet qui dit si le travail est bon, vos tests par exemple.
Dites une fois à volee laquelle c'est, et To review affiche l'une de ces cinq réponses :

| Il dit | Quand |
| --- | --- |
| `tested on this result` (testé sur ce résultat) | La vérification a réussi sur les fichiers livrés, exactement |
| `changed since the test` (changé depuis le test) | Elle a réussi, et des fichiers ont changé depuis. Il dit combien |
| `the check failed` (la vérification a échoué) | Son dernier passage a échoué |
| `never tested` (jamais testé) | volee n'en a vu aucun passage |
| `unknown` (inconnu) | volee ne peut pas le savoir, et dit pourquoi |

volee ne lance jamais la vérification : il voit un agent la lancer. Elle n'interdit rien, et vous fusionnez
ce que vous voulez. La façon de la déclarer est à la fin de cette page.

## Lire le changement

`↵` dans To review, ou `d` sur un travail fini, ouvre la **fenêtre de relecture**. Elle montre ce que la
branche de l'agent change, comme un hébergeur de code montre une pull request : les fichiers à gauche, les
changements d'un fichier à côté.

![Depuis To review, d ouvre la fenêtre de relecture sur docs-fix : un fichier et son changement, avec les lignes retirées et ajoutées. Tab passe au fichier suivant, espace le marque comme lu, et le haut dit 1 of 14 read. Puis d ouvre End the review, avec trois choix. Entrée prend le premier, et la fenêtre dit que le commit est approuvé.](../../../../../public/films/review.webp)
*La relecture se finit là où elle se lit : `d`, puis un choix. Le film est trop étroit pour les deux colonnes de `u`.*

- **Les fichiers viennent dans l'ordre où ils se lisent le mieux** : d'abord les tests, puis les interfaces
  et les données, le code, la documentation et la configuration. Les fichiers de verrou et les fichiers
  générés sont repliés à la fin.
- `tab` passe au fichier suivant, `]` et `[` au changement suivant et au précédent.
- `espace` marque un fichier comme lu. La première ligne les compte : `3 of 12 files read`
  (3 fichiers lus sur 12). La marque tombe toute seule quand l'agent change de nouveau ce fichier. Elle est à
  vous : un agent ne peut pas en poser.
- `u` met l'ancien et le nouveau côte à côte, dans un terminal d'au moins 160 colonnes. Dans To review, la même
  touche reprend votre dernière réponse, comme dans Messages.
- **Les lignes ajoutées sont vertes et les lignes retirées sont rouges**, chacune avec son signe, `+` ou `−` :
  le changement se lit donc aussi sur un écran sans couleur. Le code lui-même prend les couleurs de votre
  [thème](../reference/themes.md). Un très gros fichier reste sans couleur, et un mot dit pourquoi.

Une ligne plus longue que sa colonne finit par `…`. `u` affiche une seule colonne, deux fois plus large, et
`D` ouvre votre propre outil de diff.

Ces nombres sont verts et rouges partout où un travail donne sa taille, comme `+212 −18` sur une carte. Ce
rouge est plus discret que celui d'un agent qui vous attend.

Les fichiers modifiés sans commit ne font pas partie du changement. La ligne au-dessus des fichiers dit
combien il y en a.

[Toutes les touches de la fenêtre de relecture](../reference/keys.md)

## Lire un changement et commenter le code

![Lire un changement et commenter son code, en huit étapes. d ouvre le changement d’un travail fini : quatre fichiers à gauche, l’un d’eux à côté. tab passe à cart.js, et le crochet fermant à son changement suivant. espace marque ce fichier comme lu : 1 of 4 files read. Dans discount.js, le curseur descend à la ligne 7, c ouvre un cadre, et une remarque est tapée en anglais : arrondir au centime, car 10 % de 199 font 19,9. Un crayon reste sur la ligne et à côté du fichier. Une deuxième remarque est écrite sur une ligne de page.js, puis c la rouvre et des mots sont ajoutés. d ouvre End the review, où Send my 2 remarks est choisi. Entrée montre les deux remarques telles que l’agent les lira. Entrée les envoie, et l’agent se remet au travail.](../../../../../public/films/diff-fr.webp)
*Un changement est lu et commenté, dans volee 0.34.0. L’agent est joué par un script : aucun modèle d’IA n’a tourné. La bande au-dessus de l’écran ne fait pas partie de volee : elle dit l’étape et ses touches.*

1. **Ouvrez le changement** : `R` ouvre To review, puis `d`.
2. **Parcourez-le** : `tab` passe au fichier suivant, `]` au changement suivant.
3. **Marquez un fichier comme lu** : `espace`.
4. **Commentez une ligne** : `j` pour descendre jusqu'à la ligne, `c`, votre remarque, `↵`.
5. **Commentez un autre fichier** : `tab`, puis la même chose.
6. **Modifiez une remarque** : `c` sur la même ligne, vos mots, `↵`. Pour la retirer, effacez tout, puis `↵`.
7. **Finissez la relecture** : `d`, puis `↵` sur *Send my 2 remarks* (envoyer mes 2 remarques). Vous relisez la
   demande mot pour mot.
8. **Envoyez-la** : `↵`. L'agent se remet au travail avec cette demande.

La fenêtre de relecture et ses parties :

![La fenêtre de relecture, avec six repères. En haut, ce qui a été demandé, ce que l'agent dit avoir fait et ce que volee a vérifié. Dessous, 1 of 4 files read. À gauche, les fichiers : un test, puis trois fichiers de code, et cart.js est coché. À droite, le changement de cart.js, fichier 2 sur 4, changement 3 sur 3, avec le curseur sur une ligne retirée. En bas, les touches.](../../../../../public/review/window.webp)

1. Ce qui a été demandé, ce que l'agent dit avoir fait et ce que volee a vérifié. `v` montre toute la demande.
2. Combien de fichiers vous avez marqués comme lus.
3. Les fichiers, dans l'ordre où ils se lisent le mieux. `✓` : un fichier que vous avez marqué comme lu.
4. Où vous êtes : le fichier, et le changement dans ce fichier.
5. Le curseur, une barre à gauche de la ligne. `c` écrit sur cette ligne.
6. Les touches du moment. `?` les montre toutes.

Une ligne qui porte votre remarque :

![Une partie de la fenêtre de relecture après une remarque. Un crayon est à gauche de la ligne 7 de discount.js, et un autre à côté de discount.js dans la liste des fichiers. La première ligne dit 1 remark to send.](../../../../../public/review/remark.webp)

1. La ligne porte un `✎` à sa gauche. Quand le curseur est dessus, la ligne du bas redit votre remarque.
2. Le fichier en porte un aussi. La première ligne compte les remarques : *1 remark to send* (1 remarque à
   envoyer).

| Touche | Ce qu'elle fait |
| --- | --- |
| `tab` `maj+tab` | Le fichier suivant, le précédent |
| `]` `[` | Le changement suivant, le précédent |
| `j` `k`, ou `↓` `↑` | Une ligne plus bas, une ligne plus haut |
| `espace` | Marque le fichier comme lu. Une deuxième fois retire la marque |
| `c` | Une remarque sur cette ligne, ou de nouveau la vôtre si elle en a une |
| `C` | Une remarque sur tout le changement |
| `s` | Montre ce qui partirait, puis l'envoie sur `↵` |
| `d` | Finit la relecture |
| `esc` | Ferme la fenêtre. Vos remarques restent des brouillons |

## Demander à une IA de l'expliquer, ou de le lire aussi

Ce sont deux avis d'une IA, et l'écran le dit. Aucun ne bloque quoi que ce soit. Chacun démarre **quand vous le
demandez**, ou **de lui-même** chaque fois qu'un agent finit un travail, si vous l'avez activé. [À quoi sert
chacun, ce qu'il peut faire et ce qu'il envoie](ai-review.md).

**L'explication** (`a`, dans To review ou dans la fenêtre de relecture) dit ce que fait le changement,
pourquoi, où regarder d'abord, et ce qu'il ne contient pas. Quand cela aide, elle dessine les parties de
votre projet que le changement touche, et un chemin à travers le code.

![Dans la fenêtre de relecture, a ouvre l'explication. Rien n'est encore écrit : trois demandes sont proposées, chacune avec sa durée et ses tokens. Entrée demande la première. Le texte arrive : ce qui change, pourquoi, et quoi regarder d'abord. La touche l montre les parties touchées, dessinées par volee à partir de git, puis le chemin d'un remboursement, dessiné par l'IA, avec les liens retrouvés dans le code.](../../../../../public/films/explain.webp)
*Le prix est dit avant que quoi que ce soit parte. C'est `volee demo` : son explication est inventée et arrive tout de suite. En vrai, comptez environ une demi-minute.*

- **Le prix est dit avant.** Le premier écran dit que rien n'a été demandé ni dépensé. Puis il propose
  l'explication, la relecture, ou les deux en une fois, chacune avec les secondes à attendre et les tokens
  qu'elle utilise, qui comptent dans votre quota Claude. Rien ne part avant `↵`. `ctrl+x` arrête une
  écriture en cours.
- **Elle est gardée pour le commit que vous lisez.** La rouvrir ne coûte rien.
- **volee vérifie ce qu'il peut.** Il ouvre chaque fichier que le chemin cite et cherche le nom à cette
  ligne. Un lien est marqué trouvé ou non trouvé, et le compte est dit : `7 of 8 links found` (7 liens
  trouvés sur 8). Un dessin dont tous les liens existent peut quand même oublier celui qui compte.
- **Elle est écrite dans votre langue**, celle que vous avez choisie [pour l'IA](make-it-yours.md). Les noms
  du code restent tels quels.

Dans un dessin des parties, le mot d'une flèche peut être coupé. En français, une ligne d'une explication
peut commencer par `:`.

**La relecture par IA** (`r`) demande à une deuxième IA de lire le changement. Ses remarques s'affichent
sous **AI review**, sur le travail, chacune à sa ligne. Elle peut laisser passer une erreur.

Cette IA ne peut que lire. Elle n'a pas de shell, donc elle ne peut pas lancer vos tests, et elle n'a aucun
outil qui écrit. Elle lit le changement que volee lui donne, et les fichiers du dossier de l'agent.

Les deux envoient le changement à Anthropic et utilisent votre quota Claude : quand vous le demandez, ou à chaque
travail fini si vous l'avez activé. [Les réglages](../start/security.md#ce-qui-sort-de-votre-machine) sont
*automatic review* (relecture automatique) et *explanation of a change* (explication d'un changement). Sur une
nouvelle installation, aucune des deux ne démarre d'elle-même ; une installation d'avant la 0.31.0 garde la
relecture activée tant que vous ne la changez pas.

## Demander une correction

Vous pouvez écrire ce qui ne va pas pendant la lecture, ligne par ligne :

- `c` écrit une remarque sur la ligne sous le curseur, `C` sur le changement entier. Une remarque est un
  **brouillon** : volee la garde, et rien n'arrive encore à l'agent.
- `s` montre ce qui partirait, mot pour mot : une seule demande avec toutes vos remarques, numérotées,
  chacune avec son fichier et sa ligne. Vous l'envoyez, vous ajoutez un mot avant, ou vous tapez `esc`.

Ou écrivez une demande d'un seul coup : `f`, sur le travail ou dans To review, puis votre texte, puis `↵`.

volee n'envoie pas la relecture par IA à l'agent : si une de ses remarques vous paraît juste, écrivez-la.
L'agent reçoit votre texte dans la même conversation, même s'il était arrêté. Son travail revient dans To
review quand il a fait un nouveau commit.

![Dans To review, sur le travail fini docs-fix, f ouvre un champ de texte. Une phrase demande de préciser sur quelle page est le lien. Une fois qu'elle est envoyée, volee le dit.](../../../../../public/films/fix.webp)
*Vous écrivez depuis le travail lui-même, sans chercher l'agent.*

Si l'écran dit *not delivered* (pas remis), rien n'est parti, et votre texte est encore là : copiez-le. Vos
brouillons restent des brouillons.

## Finir la relecture

`d`, dans la fenêtre de relecture, termine votre lecture, là où vous lisez. Vous avez trois choix :

1. **Nothing to report** (rien à signaler). volee retient que vous avez approuvé ce commit, et le travail
   quitte To review. Rien n'est fusionné.
2. **Nothing to report, and merge** (rien à signaler, et fusionner). La même chose, puis volee pose la
   question de `m`. C'est toujours vous qui tapez `y`.
3. **Send my remarks** (envoyer mes remarques). La même chose que `s`.

Les fichiers que vous n'avez pas lus sont nommés, et ne bloquent rien. volee approuve le commit que vous
avez lu, et seulement celui-là : quand l'agent fait un nouveau commit, le travail revient dans To review, et
sa ligne dit pourquoi, par exemple `↺ back: 1 commit since you approved` (de retour : 1 commit depuis votre
approbation). La fenêtre s'ouvre alors sur ce qui a changé depuis.

Vous seul approuvez. Un agent qui le demande est refusé.

## Fusionner

**Votre projet est chez un hébergeur de code ?** Il faut d'abord une pull request ouverte. Un agent lancé
depuis volee a pour consigne de ne rien pousser : tapez `w` et demandez-lui : « pousse ta branche
et ouvre une pull request ». Sans elle, volee refuse de fusionner, même si la fenêtre annonce *a merge
commit on this machine* (un commit de fusion sur cette machine).

`m` montre où va le travail, et le commit exact. `y` fusionne. `esc` ne change rien. Depuis une ligne de To
review, le premier `m` ouvre le travail, pour que vous le lisiez, et le suivant pose la question.

![Dans To review, sur le travail fini docs-fix, m ouvre le travail, et la ligne du bas dit de taper encore m pour fusionner. Le deuxième m ouvre une fenêtre qui demande s'il faut le fusionner dans main. Après y, elle dit que le travail est fusionné dans main.](../../../../../public/films/merge.webp)
*Le premier `m` montre le travail, le deuxième pose la question, et seul `y` fusionne. Ici, le projet est sur cette machine seulement.*

Ce qui se passe ensuite dépend de votre projet :

| Votre projet | Ce que fait `y` | Ce qu'il faut |
| --- | --- | --- |
| **Chez un hébergeur de code** | Fusionne la pull request, si volee sait fusionner chez [cet hébergeur](../reference/code-hosts.md). Aujourd'hui, c'est GitHub ; ailleurs il refuse, et [vous fusionnez là-bas](../reference/code-hosts.md#sur-gitlab-ou-un-autre-hébergeur) | Une pull request ouverte qui contient ce commit |
| **Sur votre machine seulement** | Fait un commit de fusion dans votre dossier principal | Que ce dossier soit sur la branche de base, et que tous les changements des fichiers suivis par git soient dans un commit |

Une fusion que vous demandez n'attend pas les [vérifications de votre hébergeur de
code](../reference/code-hosts.md), et volee ne montre pas leur état : regardez-les là-bas avant de fusionner.

Aucune branche n'est supprimée, et rien n'est jamais fait de force. Le Journal (`J`, c'est-à-dire `maj` et `j`) garde la trace de la
fusion. [Ce que volee fait, étape par étape](who-does-what.md#ce-qui-se-passe-quand-vous-fusionnez)

Si vous laissez un lead (un agent qui parle avec vous et suit tout) répondre à votre place, Claude Code
peut quand même vous poser une question avant une fusion : ses autorisations sont les siennes. Les réglages et
`volee doctor` le disent.

## Quand volee refuse de fusionner

Il dit pourquoi et ne change rien. Les raisons les plus fréquentes :

| Ce qui ne va pas | Ce que vous pouvez faire |
| --- | --- |
| La branche a bougé depuis que vous l'avez lue | L'agent a fait un nouveau commit : lisez-le, puis tapez `m` |
| Aucune pull request ouverte ne contient son dernier commit | Demandez à l'agent de pousser ce commit |
| Pas de « known GitHub host » (hébergeur GitHub connu) | Votre projet est chez un autre hébergeur de code : [fusionnez-le là-bas](../reference/code-hosts.md#sur-gitlab-ou-un-autre-hébergeur) |
| Une action de la mission n'a pas démarré | Tapez `+` sur la mission, puis `s` pour la lancer, ou retirez-la avec `volee mission drop` : une mission se fusionne une seule fois, en entier |
| C'est une version | C'est sa publication qui la fusionne : `V` [sur la mission](run-a-mission.md#préparer-une-version) |
| Un conflit | [Demandez à l'agent de le régler](when-changes-conflict.md#quand-vous-fusionnez-dans-votre-branche-principale) |
| volee ne sait pas dans quelle branche va le travail | [Indiquez `base`](../reference/settings.md) pour ce projet |

Si une fusion a commencé et que volee ne peut pas prouver qu'elle a réussi, il dit *not confirmed* (pas
confirmée), jamais *merged* (fusionnée) : regardez le dépôt, ou la pull request.

<details><summary>Tout le travail sur un seul écran</summary>

`o` sur un agent qui a fini, ou le premier `m` dans To review, ouvre le travail sur une seule page : le
résumé dans les mots de l'agent, le risque avec ses raisons, la relecture par IA, ce qui reste à faire,
les fichiers, les commits et le plan. De là, `d` lit le changement, `r` demande la relecture par IA, `f`
demande une correction, `m` fusionne, et `e` ouvre un fichier dans votre éditeur.

**Le risque suit des règles simples**, et aucune IA ne le juge. Il est élevé pour une migration de base
de données ou un chemin que vous avez déclaré sensible. Il est au moins moyen pour une dépendance, un gros
changement ou cinquante lignes sans test. *Low* (faible) veut dire qu'aucune règle ne s'est appliquée, pas
que le changement est juste. Vous le jugez plus élevé ? `K` le monte, jusqu'au prochain commit.

</details>

<details><summary>Votre propre outil de diff</summary>

`D`, dans la fenêtre de relecture, l'ouvre. Sur un agent qui travaille encore, `d` l'ouvre tout de suite :
rien n'est encore dans un commit, il n'y a donc pas de changement à relire.

Il n'y a rien à installer : c'est le diff de git, par rapport à la branche de base, dans les couleurs de votre
thème. Deux outils l'améliorent si vous les avez :

- Avec [delta](https://github.com/dandavison/delta), le code aussi est en couleurs, et les mots qui ont
  changé ressortent.
- Avec [lazygit](https://github.com/jesseduffield/lazygit), volee demande quoi ouvrir. lazygit ne montre
  que ce qui n'est pas dans un commit, alors que la vue de volee montre tout le changement.

Si vous avez choisi des couleurs pour delta ou pour le diff dans vos réglages git, volee les garde.

</details>

<details><summary>Déclarer la vérification d'un projet</summary>

```sh
volee repos check shop "cargo test --workspace"
```

`shop` est le nom de votre projet dans volee. La même commande sans texte affiche la vérification, et
`--none` la retire.

Seul un passage simple compte : ces mots exacts, depuis la racine du dossier de l'agent. Un passage à
travers un tube, dans un autre dossier, interrompu ou envoyé en arrière-plan donne `unknown`, jamais
`tested`. Des fichiers qui changent pendant le passage aussi.

</details>

<details><summary>Laisser volee fusionner de lui-même</summary>

C'est désactivé pour tous les projets. Vous l'activez projet par projet, dans [les bonnes
pratiques](good-practice.md#la-fusion-automatique) ou dans un [fichier de règles](../reference/rules.md).
Avec les règles d'origine, seul un changement à faible risque est fusionné. Vos propres règles peuvent en
permettre plus, mais jamais un changement à haut risque.

Juste avant de fusionner, volee relit le travail. Il attend tant qu'un agent de ce travail travaille encore
ou attend votre réponse, et tant qu'un fichier de son dossier n'est pas dans un commit. Le Journal dit
pourquoi.

Il lui faut aussi les vérifications de la pull request :

- tant qu'elles tournent, volee attend ;
- quand l'une échoue, ou ne peut pas être lue, il ne fusionne pas, et la fusion vous revient ;
- des vérifications qui réussissent sont lues une deuxième fois, une minute plus tard.

Dans un projet qui déclare une vérification, il ne fusionne que ce qui est `tested on this result`.

Une vérification que votre hébergeur de code affiche pour la première fois plus d'une minute après la
réussite des autres n'est pas attendue. Si vous en avez une, rendez-la obligatoire chez [votre hébergeur de
code](../reference/code-hosts.md#état-des-vérifications), pour la branche de base : volee ne passe jamais
outre une vérification obligatoire.

</details>

## Ensuite

C'est fusionné ? [Rangez](tidy-up.md) ce qui reste. Il y a encore à faire ? [Confiez un travail à un
agent](give-work.md).
