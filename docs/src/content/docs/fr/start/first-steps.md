---
title: Premiers pas
description: Installer volee, répondre à un agent, lui confier un travail, et fusionner ce qu'il a fait.
---

## Ce qu'il vous faut

- macOS ou Linux.
- Claude Code, l'agent que volee prend en charge aujourd'hui, 2.1.330 ou plus récent, déjà connecté à
  votre compte : `claude --version`.
- git 2.40 ou plus récent.
- Un projet dans git. **Vous n'en avez pas ?** Créez-en un pour vous exercer :

  ```sh
  git init -b main ~/practice && cd ~/practice
  echo "# Practice" > README.md
  git add README.md && git commit -m "First commit"
  ```

  Si git demande qui vous êtes, lancez les deux lignes qu'il affiche, avec votre nom et votre adresse,
  puis de nouveau la dernière ligne.

Pas de compte volee, pas de clé, et pas besoin d'un outil comme tmux. Les versions exactes, et ce qui
est facultatif, sont dans [Installation](../../start/installation.md#what-you-need) (en anglais).

## Installer volee

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

Elle pose un seul programme dans `~/.local/bin`, et ajoute ce dossier à votre `PATH` s'il n'y est
pas. Elle ne démarre rien et ne touche pas à votre agent. Pour lire le script avant, remplacez le `sh`
de la fin par `less`. [D'autres façons
d'installer](../../start/installation.md#other-ways-to-install) (en anglais)

**Vous verrez** `Type volee to start`. Ouvrez un nouveau terminal, et vérifiez :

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

Trois touches suffisent pour l'instant : `M` réunit ce que les agents attendent de vous, `?` donne
les touches de l'écran où vous êtes, `q` ferme. Une majuscule veut dire `maj` : `M`, c'est `maj` et
`m`.

**Vous verrez**, après `q`, votre propre terminal. Rien n'a changé sur votre machine.

## Ouvrir volee pour la première fois

```sh
volee
```

La première fois, quatre petits écrans s'ouvrent. Rien n'est écrit sans votre accord.

1. **Ce qu'il a trouvé.** Votre agent, git, et le nombre de projets où une IA a travaillé.
2. **Les couleurs.** Choisissez un thème ; l'écran change à mesure que vous avancez.
3. **Vos choix.** *connect volee to Claude Code* (relier volee à Claude Code) est coché :
   volee ajoute ses propres lignes dans `~/.claude/settings.json`, pour que vos agents le
   préviennent quand ils vous attendent. La relecture automatique n'est pas cochée : c'est une
   deuxième IA qui lit chaque travail fini, sur votre quota Claude. `espace` coche ou décoche,
   `o` montre les fichiers, `↵` puis `y` écrit.
4. **Vos projets.** Une IA peut les trouver pour vous : elle lit, ne peut modifier aucun
   fichier, et utilise votre quota Claude. Ou tapez `m` et cochez-les vous-même.

**Il affiche *No project seen* (aucun projet vu) ?** Il ne liste que ceux où une IA a travaillé. `↵`
continue. Vous ajouterez le vôtre plus tard depuis un terminal, avec son dossier :
`volee repos add ~/practice`.

Si des sessions tournent, ou si vous n'avez pas encore de lead, un écran de plus suit : **your
sessions** (vos sessions). La ligne *Create your lead* est cochée. Un lead est un agent qui
distribue le travail à d'autres, et en démarrer un utilise votre quota. Vous n'en avez pas
besoin aujourd'hui : `espace` décoche la ligne.

**Vous verrez** l'écran principal, avec vos agents si certains sont ouverts.

`esc` permet de sortir à chaque étape, et `espace`, `u`, `s` ramène ces écrans. **Si vous sortez avant que
vos choix soient écrits, la relecture automatique est activée** : les changements de chaque travail
fini partent chez Anthropic, avec votre compte Claude, et comptent dans votre quota. Pour la couper,
tapez `,` et allez sur *automatic review*.

**Vous préférez la ligne de commande, ou un seul projet ?** `volee agents setup --dry-run` dit
ce qui serait écrit, `volee agents setup` l'écrit, et avec `--project .` seulement pour le
projet où vous êtes.

## Lire l'écran

- **La ligne du haut** nomme ceux qui vous attendent, et depuis quand. S'il n'y a personne,
  aucun agent n'est bloqué.
- **À gauche**, vos agents, chacun avec son état.
- **Au milieu**, qui travaille pour qui. `v` en fait une liste, et inversement.
- **La ligne du bas** donne les touches : `M` Messages (tout ce qui vous attend), `J` Journal (ce qui a été décidé), `W`
  Worktrees (les copies où travaillent les agents).

Trois signes à connaître : un `◉` rouge vous attend, un `◐` jaune voudrait votre avis et
continue, un `✓` vert a fini. [Tous les autres](../../reference/signs.md) (en anglais).

**Vous parlez à un agent quand vous voulez**, qu'il vous attende ou non. `↵` ouvre la
conversation de celui qui est sélectionné. Vous la lisez, et rien de ce que vous tapez
ne lui parvient. `i` permet de lui écrire, `ctrl+q` arrête d'écrire, et une seconde fois ferme
la conversation. Le bord du bas de la fenêtre donne ses touches, et la dernière ligne de l'écran
dit en toutes lettres qui reçoit ce que vous tapez : volee, ou l'agent.

`w` écrit à l'agent sélectionné sans rien ouvrir : un seul message, que volee lui remet. Prenez `i` pour
une conversation, `w` pour un mot en passant.

## Répondre à votre première demande

Dans certains [modes](../../reference/agents.md#permission-modes) (en anglais), un agent accorde lui-même les
autorisations, et volee n'en a aucune à vous montrer. Lancez donc un agent qui demande. Laissez volee
ouvert, ouvrez un deuxième terminal, et allez dans un de vos projets :

```sh
cd ~/practice
claude --permission-mode default
```

Dans un dossier neuf, il demande d'abord si vous lui faites confiance : dites oui. Puis demandez-lui :
« crée un fichier vide nommé try.txt avec touch ».

1. Dans volee, la ligne du haut nomme cet agent.
2. `M` ouvre Messages, où tout ce qui vous attend est réuni. Sa demande y est, avec la commande
   telle qu'elle est.
3. `1` choisit *Allow, this time only* (autoriser cette fois seulement), `2` choisit *Deny*
   (refuser). Rien ne part encore.
4. `↵` envoie. Pendant cinq secondes, `u` reprend votre réponse.

**Vous verrez** la demande quitter Messages, puis l'agent reprendre. Dans le deuxième terminal, il dit que
le fichier est là. Ce n'était qu'un essai, supprimez-le : `rm ~/practice/try.txt`.

Messages est un raccourci, pas un passage obligé. L'agent pose la question en même temps dans sa
conversation : ici, dans le terminal où vous l'avez lancé. Répondez où vous voulez : la première
réponse compte. Pour un agent lancé depuis volee, `↵` ouvre cette conversation, et `i` permet d'y
répondre.

## Confier un travail à un agent

Tapez `espace`, `a`, `w`. Dites ce que vous voulez, avec vos mots, et vérifiez le projet. volee
trouve un nom et montre la commande sous **WILL RUN** (ce qui va être lancé). `↵` la lance.

Commencez petit : « ajoute une ligne sur l'installation dans le README, et fais un commit ».

L'agent travaille sur une copie séparée de votre projet : vos propres fichiers ne bougent pas.
Il s'ouvre dans volee. S'il demande si vous faites confiance au dossier, répondez là. Revenez lui
parler quand vous voulez, avec `↵` puis `i`.

**Vous verrez** son nom sous *MISSIONS* : c'est ainsi que volee appelle un travail que vous confiez. `●`
veut dire qu'il travaille.

Un seul agent suffit pour commencer. Le jour où vous en voudrez plusieurs : [les
rôles](../../guides/roles.md) (en anglais).

## Lire son travail, puis fusionner

Fusionner, c'est faire entrer son travail dans votre branche principale. **Rien n'est fusionné tant que
vous n'avez pas tapé `m`, puis `y`.** Le premier choix ci-dessous s'appelle *Merge it* (le fusionner), et
il ne fait qu'ouvrir le travail.

Quand l'agent a fait son commit et s'arrête, la ligne du haut dit `1 to read` (1 à lire). `M`
le range sous **TO READ**. `1`, puis `↵`, l'ouvre. **Vous verrez :**

- Le résumé, le risque estimé, les fichiers.
- **Ce qui reste à faire** : une étape oubliée, des tests en échec ou que personne n'a lancés.
- `d` montre les changements. `f` demande une correction, avec vos mots.

**Il n'est que sur votre machine, comme celui d'exercice ?** Quand le résultat vous convient, `m`, puis
`y`.

**Le projet est sur GitHub ?** Son travail y entre par une pull request, et volee a besoin de `gh`,
la commande de GitHub, connectée à votre compte.

1. Un agent lancé par volee a pour consigne de ne rien pousser. Tapez `w` et demandez-lui : « pousse ta
   branche et ouvre une pull request ».
2. Quand il dit que c'est fait, rouvrez son travail : `M`, `1`, `↵`.
3. `m`, puis `y`.

**Il est chez un autre hébergeur de code**, comme GitLab ? [Vous fusionnez
là-bas](../../reference/code-hosts.md#hosted-elsewhere) (en anglais).

**Vous verrez** `Merged` (fusionné), avec le nom de la branche où c'est entré, et `✓ merged` à côté de
l'agent. volee fusionne exactement ce que vous avez lu, et fusionner n'efface aucune branche. Et vos
fichiers à vous ?

- **Projet sur votre machine seulement :** ils contiennent maintenant le changement. C'est la première
  fois qu'ils bougent.
- **Projet sur GitHub :** ils n'ont pas bougé. `git pull`, sur votre branche principale, apporte le
  changement.

## Si vous vous arrêtez là

`q` ferme l'écran. Vos agents continuent, et `volee` le rouvre. La mission reste à l'écran tant que
vous ne l'avez pas [close](../../guides/tidy-up.md#close-a-mission) (en anglais).

Pour retirer les lignes de volee des réglages de votre agent : `volee agents remove`. Pour
enlever aussi le reste : [Tout enlever](security.md#tout-enlever).

**Ensuite :** [Est-ce sans danger ?](security.md) dit ce que volee lit, écrit et envoie.
