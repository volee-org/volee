---
title: Premiers pas
description: Installer volee, répondre à un agent, lui confier un travail et fusionner ce qu'il a fait.
---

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
L'interface est en anglais.

<!-- re-read with the next release: the tree is drawn around a trunk at every width: the lead on top, a branch for
each mission on one side of the trunk, and a card for each agent that keeps its place whatever the agent does. Under a
card, what the agent runs. A narrow terminal no longer shows an indented list. The films that show the tree are made
again. -->

Les films de ce guide sont pris dans un terminal étroit, pour rester lisibles sur un téléphone. Dans un terminal plus
large, les mêmes écrans montrent plus de choses à la fois : vos agents à gauche, et une carte pour chacun dans l'arbre.

Trois touches suffisent pour l'instant : `M` réunit ce que les agents attendent de vous, `?` donne
les touches de l'écran où vous êtes, `q` ferme. Les majuscules se tapent avec `maj` : `M`, c'est `maj` et
`m`.

![volee s'ouvre sur des agents inventés, présentés en arbre. La sélection descend jusqu'à docs-fix, qui a fini. Messages s'ouvre sur lui et propose la suite, puis se ferme, et l'arbre revient.](../../../../../public/films/look-around.webp)
*`M` s'ouvre sur l'agent sélectionné, quand il attend quelque chose de vous. `esc` ramène toujours en arrière.*

**Vous retrouverez**, après `q`, votre propre terminal. Rien n'a changé sur votre machine.

## Ouvrir volee pour la première fois

<!-- remove with the next release: where to type volee the first time. The session of the AI starts in an empty
folder of volee's own. -->

Sur l'un des écrans, une IA peut vous aider. Commencez dans un dossier vide, où elle n'a rien à lire
([pourquoi](first-start.md#ce-quelle-peut-lire)) :

```sh
mkdir -p ~/volee-start && cd ~/volee-start
claude
```

Claude Code demande si vous faites confiance à ce dossier. Choisissez *Yes, I trust this folder* (oui, je fais confiance à ce
dossier) avec `↓`, puis `↵` : la réponse déjà sélectionnée peut être *No, exit* (non, quitter). Quittez ensuite avec `/exit`.
Sans cet accord, l'IA ne peut pas démarrer. Dans le même dossier :

```sh
volee
```

Après cette première fois, tapez `volee` où vous voulez.

La première fois, quatre petits écrans se suivent. Rien ne change dans vos réglages ni dans vos projets sans votre
accord.

1. **Ce qu'il a trouvé.** Votre agent, git, et le nombre de projets où une IA a travaillé.
2. **Les couleurs.** Choisissez un thème : l'écran change à mesure que vous parcourez la liste.
3. **Vos choix.** *connect volee to Claude Code* (relier volee à Claude Code) est coché :
   volee ajoute ses propres lignes dans `~/.claude/settings.json`, pour que vos agents le
   préviennent quand ils vous attendent. La relecture automatique, elle, n'est pas cochée : une
   deuxième IA lirait chaque travail fini, sur votre quota Claude. `espace` coche ou décoche,
   `o` montre les fichiers, `↵` puis `y` enregistre. **Allez jusqu'à ce `y`** : si vous quittez avant,
   la relecture automatique est activée.
4. **Vos projets.** Une IA peut les trouver pour vous : elle lit, n'a aucun outil pour modifier un
   fichier et utilise votre quota Claude. volee lui demande de n'ouvrir que ce qui décrit un projet, et [rien ne
   l'empêche de lire plus](first-start.md#ce-quelle-peut-lire). C'est vous qui validez la liste. Sinon, tapez `m` et
   cochez-les vous-même, sans IA.

<!-- re-read with the next release: the screen of the AI changes its words. At 100x30, in this order:
"↵ opens a session here, in volee. volee asks it to read only the marks of projects. Nothing prevents it from reading
more, with your rights and settings. m does this step by hand, with no AI."
"The marks are README, CLAUDE.md and the like; it is asked to stay out of keys, credentials, .env files and ~/.config.
It has no tool to edit files; Claude Code asks before a command, unless your settings allow it. volee follows the
session here. It uses your account's quota."
"m  no AI: tick the projects yourself"
At 80x24: the first three lines, then "↓ 5 more below".
The session starts in an empty folder of volee's own, wherever volee was typed: "It starts in an empty folder of
volee's own: Claude Code asks once if you trust it." When Claude Code does not start it, the screen says "Not started
yet. Claude Code says: <the whole reason of Claude Code> · It often asks you to trust volee's empty folder first: t
opens Claude Code there, in volee. Answer, close it, and the session starts. m goes on without an AI." The reason seen
for real: "Workspace not trusted. Run `claude` in <folder>/first-start once and accept the trust prompt, then retry."
The keys: "↵ start it again   t open Claude Code there   m by hand   c check again   esc skip". t opens "Trust this
folder?" in volee, with "No, exit" chosen already; after the answer, a window says "the program ended · … esc closes".
Seen for real: No brings back to that screen, Yes starts the session. Not seen: that screen at 80x24. The page will
say: press t once, and volee never answers in your place. -->

**L'écran affiche *No project seen* (aucun projet vu) ?** Il ne liste que les projets où une IA a déjà
travaillé. Continuez avec `↵`. Vous ajouterez le vôtre plus tard, depuis un terminal, en donnant son
dossier : `volee repos add ~/practice`.

Si des sessions tournent, ou si vous n'avez pas encore de lead, un autre écran suit : **your
sessions** (vos sessions). La ligne *Create your lead* (créer votre lead) y est cochée. Un lead est un
agent qui distribue le travail à d'autres, et il utilise votre quota. Vous n'en avez pas besoin
aujourd'hui : décochez la ligne avec `espace`. Si rien n'est coché, c'est `esc` qui continue, pas `↵`.

Le dernier écran dit *you're set* (tout est prêt). `↵` ouvre volee.

**Vous verrez** l'écran principal, avec vos agents. Si aucun n'est ouvert, l'écran le dit et explique
comment en lancer un.

**Claude Code est-il bien relié ?** Dans un autre terminal, lancez `volee doctor` : la ligne `hooks`
dit `the account's hooks cover every session`.

Que regarde volee, et que peut lire cette IA ? [Le premier démarrage](first-start.md) le dit en détail.

<!-- re-read with the next release: the automatic review is off until you choose it on a new installation, and an installation that already runs keeps it on. -->

Vous pouvez sortir à chaque étape avec `esc`. Pour changer la liste plus tard, tapez `espace`, `u`, `s`. **Si vous
sortez avant d'avoir enregistré vos choix, la relecture automatique est activée** : les changements de
chaque travail fini partent chez Anthropic, avec votre compte Claude, et comptent dans votre quota. Pour
la désactiver, tapez `,` et allez sur *automatic review* (relecture automatique).

**Vous préférez la ligne de commande, ou un seul projet ?** `volee agents setup --dry-run` dit
ce qui serait écrit, et `volee agents setup` l'écrit. Ajoutez `--project .` pour vous limiter au projet
où vous êtes.

## Lire l'écran

<!-- re-read with the next release: the list is the tree put in lines: a branch before each name, no column for the
role (it is read where the row is, and ◆ is before the name of what leads), and `s` changes its order. To check: "The
tree shows only the group of the agent you selected", and the list hidden under 100 columns. -->

- **La ligne du haut** nomme les agents qui vous attendent et dit depuis quand. Si elle ne nomme personne,
  aucun agent n'est bloqué.
- **À gauche**, vos agents, chacun avec son état. Dans un terminal de moins de 100 colonnes, cette liste est cachée :
  `tab` l'ouvre.
- **Au milieu**, vos agents encore : en arbre, qui montre qui travaille pour qui, ou en liste. volee commence par
  la liste quand vous avez ouvert tous vos agents vous-même. `v` passe de l'un à l'autre.
  L'arbre ne montre que le groupe de l'agent sélectionné, la liste les montre tous.
- **La ligne du bas** donne les touches : `M` Messages (tout ce qui vous attend), `J` Journal (ce qui a été décidé), `W`
  Worktrees (les copies où travaillent les agents).

Trois signes à connaître : un `◉` rouge vous attend, un `◐` jaune voudrait votre avis mais
continue, un `✓` vert a fini. [Tous les autres, et quoi faire](../reference/signs.md#létat-dun-agent).

**Vous parlez à un agent quand vous voulez**, qu'il vous attende ou non. `↵` ouvre la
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

![Le menu s'ouvre avec espace, puis a et w. Dans la fenêtre d'une nouvelle mission, une phrase est tapée : Show the empty state. Le nom show-empty-state vient tout seul. Après Entrée, un nouvel agent est dans l'arbre.](../../../../../public/films/launch.webp)
*volee tire le nom de vos mots. La démo ne lance rien, et le dit : en vrai, la conversation de l'agent s'ouvre. L'arbre ne montre que son groupe, et `tab` donne la liste complète.*

Commencez petit : « ajoute une ligne sur l'installation dans le README, et fais un commit ».

L'agent travaille sur une copie séparée de votre projet : vos propres fichiers ne bougent pas. Cette copie est
dans un nouveau dossier du projet, `.claude/`, que `git status` montre ensuite. L'agent s'ouvre dans volee. S'il demande si vous faites confiance au dossier, choisissez *Yes, I trust this folder* dans sa
conversation. Revenez lui parler quand vous voulez, avec `↵` puis `i`.

**Vous verrez** son nom sur l'écran principal. Dans la liste de gauche, il est sous *MISSIONS* : c'est ainsi que volee
appelle un travail que vous confiez. `●` veut dire qu'il travaille.

Un seul agent suffit pour commencer. Le jour où vous en voudrez plusieurs, lisez [les
rôles](../guides/roles.md).

## Lire un travail, puis le fusionner

Fusionner, c'est faire entrer le travail de l'agent dans votre branche principale. **Ici, rien n'est fusionné tant
que vous n'avez pas tapé `m`, puis `y`.** (Une [règle ou un lead](security.md#qui-peut-dire-oui) peuvent
aussi fusionner, une fois que vous les avez mis en place.) Dans Messages, le premier choix s'appelle
*Merge it* (le fusionner), mais il ne fait qu'ouvrir le travail.

Quand l'agent a fait son commit et fini son tour, la ligne du haut dit `1 to read` (1 à lire). `M`
montre son travail sous **TO READ** (à lire), ou par un `✓` dans la rangée du haut si votre terminal est étroit. `1`, puis `↵`, l'ouvre. **Vous verrez :**

- Le résumé, le risque estimé, les fichiers.
- **Ce qui reste à faire**, s'il y a quelque chose : une étape oubliée, des tests en échec. *no test run seen*, à
  côté des fichiers, veut dire que volee n'a vu personne lancer les tests.
- Avec `d`, les changements. `q` les ferme, pas `esc`. Si vous avez lazygit, volee demande
  d'abord avec quoi les ouvrir, et `↵` choisit sa propre vue. Avec `f`, vous demandez une correction, dans vos mots.

![Dans Messages, le premier choix d'un travail fini est envoyé. Le travail s'ouvre, avec son résumé, son risque, ce qu'il laisse ouvert et ses fichiers.](../../../../../public/films/read.webp)
*Rien n'est encore fusionné : _Merge it_ (le fusionner) ouvre seulement le travail, pour que vous le lisiez. C'est `m`, puis `y`, qui le fusionne.*

**Votre projet n'existe que sur votre machine, comme celui d'exercice ?** Quand le résultat vous
convient, tapez `m`, puis `y`.

**Votre projet est sur GitHub ?** Le travail y entre par une pull request (une demande de fusion), et volee
a besoin de `gh`, la commande de GitHub, connectée à votre compte.

1. Un agent lancé par volee ne doit rien pousser vers GitHub de lui-même : c'est écrit dans ses
   consignes. Tapez `w` et demandez-lui : « pousse ta branche et ouvre une pull request ».
2. Quand il dit que c'est fait, rouvrez son travail : `M`, `1`, `↵`.
3. Tapez `m`, puis `y`.

**Votre projet est chez un autre hébergeur de code**, comme GitLab ? [Vous fusionnez
là-bas](../reference/code-hosts.md#sur-gitlab-ou-un-autre-hébergeur).

**Vous verrez** `Merged` (fusionné), avec le nom de la branche de destination. La ligne du haut peut encore dire
`1 to read` : c'est maintenant le compte rendu de l'agent. Ouvrez-le avec `M`, `1`, `↵`, et `✓ merged` s'affiche
à côté de l'agent. volee fusionne exactement ce que vous avez lu et n'efface aucune branche.

<!-- remove with the next release: the wrong words on the bottom line after a merge opened from Messages. -->

Avec la 0.30.0, la ligne du bas peut dire *That request is gone... Nothing was sent.* (cette demande n'est plus
là, rien n'a été envoyé). **Votre travail est quand même fusionné** si la fenêtre dit `Merged`, ou si le Journal
(`J`) le dit.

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
