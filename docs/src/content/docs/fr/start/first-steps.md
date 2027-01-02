---
title: Premiers pas
description: Installer volee, répondre à un agent, lui confier un travail et fusionner ce qu'il a fait.
---

## Tout le chemin, en un film

![Un travail dans volee, en sept étapes. Une phrase est tapée dans la fenêtre new mission, qui montre la commande qu’elle va lancer, et l’agent démarre. Sa carte dit ce qu’il fait. Il demande à lancer npm test : Messages montre la commande, et Allow, this time only est envoyé. Son travail est fini : To review dit ce qui a été demandé, ce que l’agent dit avoir fait et ce que volee a vérifié. Le changement est lu fichier par fichier, les tests d’abord. Une remarque est écrite sur une ligne de page.js et part en une seule demande de correction, relue mot pour mot avant son envoi. L’agent corrige, le travail revient avec deux commits, et il est fusionné dans main : volee dit le commit de fusion et sa preuve.](../../../../../public/films/story-fr.webp)
*Un travail, de la phrase qui le demande à sa fusion, dans volee 0.34.0. L’agent est joué par un script : aucun modèle d’IA n’a tourné. La bande au-dessus de l’écran ne fait pas partie de volee : elle dit l’étape et ses touches.*

1. **Lancez un travail** : `espace`, `a`, `w`, votre phrase, `tab`, `→` pour choisir le projet, `↵`. volee montre
   la commande, puis la lance. Dès que vous avez un lead, vous lui dites la même phrase et c'est lui qui ouvre
   la mission : les deux donnent la même mission.
2. **L'agent travaille** : `esc` quitte sa conversation, que volee ouvre après un lancement. Sa carte dit ce
   qu'il fait.
3. **Il demande, vous répondez** : `M`, puis `1` et `↵`.
4. **Son travail est fini** : `esc`, puis `R` ouvre To review.
5. **Lisez le changement** : `d`, puis `tab` d'un fichier à l'autre.
6. **Écrivez une remarque sur une ligne** : `j` pour descendre jusqu'à la ligne, `c`, votre remarque, `↵`, puis `d`, `↵` et
   `↵` pour l'envoyer.
7. **Il corrige, vous fusionnez** : `esc`, `R`, puis `m`, `m` et `y`.

La suite de cette page reprend ces étapes une à une, sur votre machine.

## Ce qu'il vous faut

- Claude Code, déjà connecté à votre compte.
- Un projet dans git. **Vous n'en avez pas ?** Créez-en un pour vous exercer :

  ```sh
  git init -b main ~/practice && cd ~/practice
  echo "# Practice" > README.md
  git add README.md && git commit -m "First commit"
  ```

  Si git demande qui vous êtes, lancez les deux lignes qu'il affiche, avec votre nom et votre adresse,
  puis relancez la dernière ligne ci-dessus.

Vous n'avez besoin ni d'un compte volee, ni d'une clé, ni d'un outil comme tmux.

## Installer volee

[Une seule commande](installation.md) suffit. Ouvrez ensuite un nouveau terminal et vérifiez :

```sh
volee --version
```

**Vous verrez** `volee` et un numéro.

## Regarder d'abord

```sh
volee demo
```

C'est la vraie interface, avec des agents inventés. Répondez-leur, ouvrez-les, fusionnez leur
travail : rien de tout cela n'existe. La démo ne lance aucun agent et ne coûte rien.

Une limite de cette démo : elle montre le même changement inventé pour chaque travail fini. La liste
dit donc `+15 −12` pour `docs-fix`, et sa relecture montre un changement plus gros, demandé avec d'autres
mots. Avec vos propres agents, chaque travail montre son propre changement.
L'interface est en anglais.

Lead, coordinateur, worker : chacun est un agent, la même session Claude Code. Seul son rôle change : ce qui lui est demandé. Un **lead** est un agent qui
parle avec vous et suit tout, un **coordinateur** un agent qui mène une mission, un **worker** un agent qui fait une tâche dans un projet. [Qui est qui](../guides/roles.md)

Le milieu de l'écran est un arbre : le lead en haut, une branche par mission, et une carte par agent. Une carte
garde sa place quoi que fasse son agent, et ce que l'agent fait tourner est écrit dessous.

Les films de ce guide sont pris dans un terminal étroit, pour rester lisibles sur un téléphone. Un terminal plus
large ajoute la liste de vos agents à gauche, et plus de lignes sur chaque carte.

Quatre touches suffisent pour l'instant : `M` réunit ce que les agents vous demandent, `R` le travail qu'ils ont
fini, `?` donne les touches de l'écran où vous êtes, `q` ferme. Les majuscules se tapent avec `maj` : `M`, c'est
`maj` et `m`.

![volee s'ouvre sur des agents inventés, présentés en arbre de cartes. La sélection monte sur la mission refunds, puis redescend sur refunds-api, qui demande une autorisation. M ouvre Messages sur sa demande, Échap le ferme, et l'arbre revient.](../../../../../public/films/look-around.webp)
*`M` s'ouvre sur l'agent sélectionné, quand il attend quelque chose de vous. `esc` ramène toujours en arrière.*

**Vous retrouverez**, après `q`, votre propre terminal. Rien n'a changé sur votre machine.

## Ouvrir volee pour la première fois

```sh
volee
```

Tapez-le où vous voulez. La première fois, quelques petits écrans se suivent. Rien ne change dans vos réglages ni
dans vos projets sans votre accord.

1. **La langue de l'IA.** Un seul champ : la langue dans laquelle vos agents vous écrivent. Il contient ce que
   volee suppose. `↵` garde ce qui est écrit, `esc` passe. Les écrans de volee, eux, restent en anglais.
2. **Ce qu'il a trouvé.** Votre agent, git, et le nombre de projets où une IA a travaillé.
3. **Les couleurs.** Choisissez un thème : l'écran change à mesure que vous parcourez la liste.
4. **Les bonnes pratiques.** Ce que volee peut faire de lui-même. Trois choix : *volee looks after it* (volee
   s'en occupe), *volee proposes* (volee propose), *never* (jamais). Le curseur est sur *volee proposes* : volee ne
   fait alors rien de lui-même, il conseille seulement, et une touche dit oui.
   [Ce que fait chaque choix](../guides/good-practice.md)
5. **Vos choix.** *connect volee to Claude Code* (relier volee à Claude Code) est coché :
   volee ajoute ses propres lignes dans `~/.claude/settings.json`, pour que vos agents le
   préviennent quand ils vous attendent. La relecture automatique, elle, n'est pas cochée : une
   deuxième IA lirait chaque travail fini, sur votre quota Claude. `espace` coche ou décoche,
   `o` montre les fichiers, `↵` puis `y` enregistre.
6. **Vos projets.** Une IA peut les trouver pour vous, sur votre quota Claude. Elle liste vos dossiers et ne lit
   que les fichiers qui décrivent un projet : volee refuse le reste, quoi que permettent vos propres réglages
   ([ce qu'elle peut lire](first-start.md#ce-quelle-peut-lire)). Elle démarre dans un dossier vide, propre à
   volee, et Claude Code demande une fois si vous faites confiance à ce dossier : `t` ouvre sa question dans volee,
   et la réponse vous appartient. C'est vous qui validez la liste. Sinon, tapez `m` et cochez les projets
   vous-même, sans IA.

**L'écran affiche *No project seen* (aucun projet vu) ?** Il ne liste que les projets où une IA a déjà
travaillé. Continuez avec `↵`. Vous ajouterez le vôtre plus tard, depuis un terminal, en donnant son
dossier : `volee repos add ~/practice`.

Si des sessions tournent, ou si vous n'avez pas encore de lead, un autre écran suit : **your
sessions** (vos sessions). La ligne *Create your lead* (créer votre lead) y est cochée. Un lead est un
agent qui distribue le travail à d'autres, et il utilise votre quota. Vous n'en avez pas besoin
aujourd'hui : placez le curseur sur cette ligne et tapez `espace` pour la décocher. Rien ne démarre avant
que vous tapiez `↵` sur cet écran. Si rien n'est coché, c'est `esc` qui continue, pas `↵`.

Le dernier écran dit *you're set* (tout est prêt). `↵` ouvre volee.

**Vous verrez** l'écran principal, avec vos agents. Si aucun n'est ouvert, l'écran le dit et explique
comment en lancer un.

**Claude Code est-il bien relié ?** Dans un autre terminal, lancez `volee doctor` : la ligne `hooks`
dit `the account's hooks cover every session`.

Que regarde volee, et que peut lire cette IA ? [Le premier démarrage](first-start.md) le dit en détail.

Vous pouvez sortir à chaque étape avec `esc`. Pour changer la liste plus tard, tapez `espace`, `u`, `s`. La
relecture automatique reste désactivée tant que vous ne la cochez pas : pour la changer plus tard, tapez `,` et
allez sur *automatic review* (relecture automatique).

**Vous préférez la ligne de commande, ou un seul projet ?** `volee agents setup --dry-run` dit
ce qui serait écrit, et `volee agents setup` l'écrit. Ajoutez `--project .` pour vous limiter au projet
où vous êtes.

## Lire l'écran

- **La ligne du haut** nomme les agents qui vous attendent et dit depuis quand. Si elle ne nomme personne,
  aucun agent n'est retenu. À droite, elle compte les travaux finis que vous n'avez pas encore lus.
- **À gauche**, vos agents, chacun avec son état. Dans un terminal de moins de 100 colonnes, cette liste est cachée :
  `tab` l'ouvre.
- **Au milieu**, vos agents encore, en arbre de cartes, qui montre qui travaille pour qui. `v` en fait une liste,
  une ligne par agent, et revient à l'arbre.
- **La ligne du bas** donne les touches : `M` Messages (qui vous attend), `R` To review (le travail fini), `J`
  Journal (ce qui a été décidé), `W` Worktrees (les copies où travaillent les agents), `H` History (les missions
  que vous avez closes).

Avec deux leads ou plus, l'arbre montre un lead à la fois. Une rangée d'onglets les nomme, et `]` et `[` passent
de l'un à l'autre. [Toutes les touches, écran par écran](../reference/keys.md)

Trois signes à connaître : un `◉` rouge vous attend, un `◐` jaune voudrait votre avis mais
continue, un `✓` vert a fini. [Tous les autres, et quoi faire](../reference/signs.md#létat-dun-agent).

**Vous pouvez parler à un agent quand vous voulez**, qu'il vous attende ou non. `↵` ouvre la
conversation de celui qui est sélectionné. Vous la lisez, et rien de ce que vous tapez
ne lui parvient. Tapez `i` pour lui écrire et `ctrl+q` pour cesser d'écrire. Un second `ctrl+q` ferme
la conversation. Le bord du bas de la fenêtre donne ses touches, et la dernière ligne de l'écran
dit en toutes lettres qui reçoit ce que vous tapez : volee, ou l'agent.

`w` écrit à l'agent sélectionné sans rien ouvrir : c'est un seul message, que volee lui remet. `i`
convient à une conversation, `w` à un mot en passant.

## Répondre à votre première demande

Dans certains [modes](../reference/agents.md#les-modes-dautorisation), un agent s'accorde lui-même les
autorisations, et volee n'a rien à vous montrer. Pour cet essai, lancez donc un agent qui demande.
Laissez volee ouvert, ouvrez un deuxième terminal et allez dans un de vos projets :

```sh
cd ~/practice
claude --permission-mode default
```

Dans un dossier neuf, il demande d'abord si vous lui faites confiance : choisissez *Yes, I trust this folder*, puis `↵`. Demandez-lui ensuite :
« crée un fichier vide nommé try.txt avec touch ».

1. Dans volee, la ligne du haut nomme cet agent.
2. `M` ouvre Messages, où tout ce qui vous attend est réuni. Sa demande y est, avec la commande
   exacte.
3. `1` choisit *Allow, this time only* (autoriser cette fois seulement), `2` choisit *Deny*
   (refuser). Rien ne part encore.
4. `↵` envoie. Pendant cinq secondes, `u` annule l'envoi.

**Vous verrez** *It arrived* (elle est arrivée) dans Messages, puis l'agent reprendre. Dans le deuxième terminal, il dit que
le fichier est là. Ce n'était qu'un essai, supprimez-le : `rm ~/practice/try.txt`.

![Messages s'ouvre sur un agent qui demande à lancer make migrate. L'autorisation pour cette fois est choisie, puis envoyée. Une barre compte cinq secondes, et volee dit que la réponse est arrivée.](../../../../../public/films/answer-a-permission.webp)
*`1` ne fait que choisir. Après `↵`, la réponse attend cinq secondes avant de partir : `u` la reprend. Le film coupe cette attente, là où l'image s'assombrit.*

Messages est un raccourci, pas un passage obligé. L'agent pose la question en même temps dans sa
conversation : ici, dans le terminal où vous l'avez lancé. Répondez où vous voulez, la première
réponse compte. Si l'agent a été lancé depuis volee, `o` dans Messages, ou `↵` sur l'écran principal,
ouvre cette conversation, et `i` vous laisse y répondre.

## Confier un travail à un agent

Tapez `espace`, `a`, `w`. Dites ce que vous voulez, avec vos mots. `tab` passe à la ligne `repository` (le
projet) : vérifiez-la, `←` `→` en changent. Le vôtre n'y est pas ? Tapez `→` jusqu'à *a path* (un chemin), puis
`tab`, et tapez son dossier, par exemple `~/practice`. volee trouve un nom et
montre la commande sous **WILL RUN** (ce qui va être lancé). `↵` la lance.

![Le menu s'ouvre avec espace, puis a et w. Dans la fenêtre d'une nouvelle mission, une phrase est tapée : Show the empty state. Le nom show-empty-state vient tout seul. Après Entrée, une nouvelle carte est dans l'arbre.](../../../../../public/films/launch.webp)
*volee tire le nom de vos mots. La démo ne lance rien, et le dit : en vrai, la conversation de l'agent s'ouvre.*

Commencez petit : « ajoute une ligne sur l'installation dans le README, et fais un commit ».

Plus tard, si vous choisissez d'avoir un lead, un agent qui parle avec vous et suit tout, il fait la même
chose à partir d'une seule de vos phrases. [Travailler avec un lead](../guides/work-with-a-lead.md)

L'agent travaille sur une copie séparée de votre projet : vos propres fichiers ne bougent pas. Cette copie est
dans un nouveau dossier du projet, `.claude/`, que `git status` montre ensuite. L'agent s'ouvre dans volee. S'il demande si vous faites confiance au dossier, choisissez *Yes, I trust this folder* dans sa
conversation. Revenez lui parler quand vous voulez, avec `↵` puis `i`.

**Vous verrez** sa carte dans l'arbre, qui dit `working` (au travail). Dans la liste de gauche, il est sous
*MISSIONS* : c'est ainsi que volee appelle un travail que vous confiez.

Un seul agent suffit pour commencer. Le jour où vous en voudrez plusieurs, lisez [Qui est
qui](../guides/roles.md).

## Lire un travail, puis le fusionner

Fusionner, c'est faire entrer le travail de l'agent dans votre branche principale. **Ici, rien n'est fusionné tant
que vous n'avez pas tapé `m`, puis `y`.** (Une [règle ou un lead](security.md#qui-peut-dire-oui) peuvent
aussi fusionner, une fois que vous les avez mis en place.)

Quand l'agent a fait son commit et fini son tour, la ligne du haut dit `✓ 1 to review` (1 à relire). `R` ouvre
**To review**, avec son travail sur une ligne. **Vous verrez :**

- **Ce qu'est ce travail**, en trois parties : ce qui a été demandé, ce que l'agent dit avoir fait, et ce que
  volee a vérifié lui-même.
- Avec `↵`, les changements, fichier par fichier, comme on lit une pull request. `esc` les ferme.
- Avec `m`, d'abord le travail entier : son résumé, le risque estimé, ses fichiers, et **ce qui reste à faire**,
  s'il y a quelque chose : une étape qui n'est pas faite, des tests qui ont échoué. *no test run seen*, à côté des fichiers, veut
  dire que volee n'a vu personne lancer les tests.
- Avec `f`, vous demandez une correction, dans vos mots.

Dans la démo de la page d'accueil, ou dans `volee demo`, vous avez peut-être fusionné autrement. C'est la même
fusion. Depuis To review, `↵` ouvre les changements, `d` termine la relecture, `2` dit *Nothing to report, and merge*
(rien à signaler, et fusionner), et `y` fusionne. Ce chemin lit d'abord, là où `m` va tout droit à la fusion. Les deux
finissent par le même `y`.

![To review s'ouvre avec R. La fenêtre montre trois travaux finis et le premier, docs-fix, en trois parties : ce qui était demandé, ce que l'agent dit avoir fait, et ce que volee a vérifié lui-même. Échap revient à l'arbre.](../../../../../public/films/to-review.webp)
*Une seule fenêtre pour le travail fini. `DONE` est la parole de l'agent, `TO KNOW` ce que volee a vérifié lui-même.*

**Votre projet n'existe que sur votre machine, comme celui d'exercice ?** Quand le résultat vous
convient, tapez `m` sur le travail ouvert, puis `y`.

**Votre projet est sur GitHub ?** Le travail y entre par une pull request (une demande de fusion), et volee
a besoin de `gh`, la commande de GitHub, connectée à votre compte.

1. Un agent lancé par volee ne doit rien pousser vers GitHub de lui-même : c'est écrit dans ses
   consignes. Tapez `w` et demandez-lui : « pousse ta branche et ouvre une pull request ».
2. Quand il dit que c'est fait, rouvrez son travail : `R`, puis `m`.
3. Tapez encore `m`, puis `y`.

**Votre projet est chez un autre hébergeur de code**, comme GitLab ? [Vous fusionnez
là-bas](../reference/code-hosts.md#sur-gitlab-ou-un-autre-hébergeur).

**Vous verrez** `Merged` (fusionné), avec le nom de la branche de destination. volee fusionne exactement ce que
vous avez lu, et fusionner ne supprime aucune branche.

Et vos fichiers à vous ?

- **Projet sur votre machine seulement :** ils contiennent maintenant le changement. C'est la première
  fois qu'ils bougent.
- **Projet sur GitHub :** ils n'ont pas bougé. `git pull`, sur votre branche principale, apporte le
  changement.

## Si vous vous arrêtez là

`q` ferme l'écran. Vos agents continuent, et la commande `volee` le rouvre. La mission reste à l'écran tant que
vous ne l'avez pas [close](../guides/tidy-up.md#clore-une-mission).

Pour retirer les lignes de volee des réglages de votre agent : `volee agents remove`. Pour
enlever aussi le reste : [Tout enlever](security.md#tout-enlever).

**Ensuite :** [votre façon de travailler](../guides/your-way.md) dit ce que vous pouvez ajouter, et ce dont vous pouvez
vous passer. [Est-ce sans danger ?](security.md) dit ce que volee lit, écrit et envoie.
