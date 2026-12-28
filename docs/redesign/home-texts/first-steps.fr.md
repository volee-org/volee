<!-- « Premiers pas », pour la 0.30.0. Mêmes faits que
     first-steps.en.md, preuves dans proofs.md. -->

# Premiers pas

À la fin de cette page, volee est installé et montre vos agents. Vous aurez répondu à une
demande, confié un travail à un agent, et fusionné ce qu'il a fait. Vous pouvez vous arrêter
après n'importe quelle étape.

## Ce qu'il vous faut

- macOS, ou un Linux avec glibc 2.35 ou plus récent (Ubuntu 22.04, Debian 12).
- Claude Code, l'agent que volee prend en charge aujourd'hui, 2.1.330 ou plus récent. Pour voir
  votre version : `claude --version`.
- git 2.40 ou plus récent.
- Pour fusionner un projet qui est sur GitHub : sa commande `gh`, connectée à votre compte. Un
  projet qui n'est que sur votre machine n'a besoin de rien de plus. Chez [un autre hébergeur de
  code](code-hosts.md) (en anglais), comme GitLab, volee ne sait pas fusionner : vous le faites
  là-bas.

Pas de compte volee, pas de clé, et pas besoin d'un outil comme tmux.

## Installer volee

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

Vous préférez le lire avant ? Remplacez le `sh` de la fin par `less`.

Le script télécharge volee depuis GitHub et pose un seul programme dans `~/.local/bin`. Si ce
dossier n'est pas dans votre `PATH`, il ajoute une ligne aux fichiers de votre shell. Il ne
démarre rien et ne touche pas à votre agent. [Tout ce qu'il écrit](security.md).

**Vous verrez** `Type volee to start`. Ouvrez un nouveau terminal, et vérifiez :

```sh
volee --version
```

## Regarder d'abord

```sh
volee demo
```

C'est la vraie interface, avec des agents inventés. Répondez-leur, ouvrez-les, fusionnez leur
travail : rien de tout cela n'existe. La démo ne lance aucun agent et ne coûte rien.
L'interface est en anglais.

Trois touches suffisent pour l'instant : `M` réunit ce que les agents attendent de vous, `?` donne
les touches de l'écran où vous êtes, `q` ferme.

## Ouvrir volee pour la première fois

```sh
volee
```

La première fois, quatre petits écrans s'ouvrent. Rien n'est écrit sans votre accord.

1. **Ce qu'il a trouvé.** Votre agent, git, et le nombre de projets où une IA a travaillé.
2. **Les couleurs.** Choisissez un thème ; l'écran change à mesure que vous avancez.
3. **Vos choix.** *connect volee to Claude Code* (relier volee à Claude Code) est coché :
   volee ajoute ses propres lignes dans `~/.claude/settings.json`, pour que vos agents le
   préviennent quand ils vous attendent. La relecture automatique n'est pas cochée : elle
   utilise votre quota Claude. `espace` coche ou décoche, `o` montre les fichiers, `↵` puis
   `y` écrit.
4. **Vos projets.** Une IA peut les trouver pour vous : elle lit, ne peut modifier aucun
   fichier, et utilise votre quota Claude. Ou tapez `m` et cochez-les vous-même.

Si des sessions tournent, ou si vous n'avez pas encore de lead, un écran de plus suit : **your
sessions** (vos sessions). La ligne *Create your lead* est cochée. Un lead est un agent qui
distribue le travail à d'autres, et en démarrer un utilise votre quota. Vous n'en avez pas
besoin aujourd'hui : `espace` décoche la ligne.

`esc` permet de sortir à chaque étape. `espace`, `u`, `s` ramène ces écrans. Si vous sortez
avant que **vos choix** soient écrits, la relecture automatique est activée : `,` ouvre les
réglages, où vous la coupez.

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
continue, un `✓` vert a fini.

**Vous parlez à un agent quand vous voulez**, qu'il vous attende ou non. `↵` ouvre la
conversation de celui qui est sélectionné. Vous la lisez, et rien de ce que vous tapez
ne lui parvient. `i` permet de lui écrire, `ctrl+q` arrête d'écrire, et une seconde fois ferme
la conversation. Le bord du bas de la fenêtre donne ses touches, et la dernière ligne de l'écran
dit en toutes lettres qui reçoit ce que vous tapez : volee, ou l'agent.

## Répondre à votre première demande

Dans certains [modes](agents.md#permission-modes) (en anglais), un agent accorde lui-même les
autorisations, et volee n'en a aucune à vous montrer. Lancez donc un agent qui demande, dans un
de vos projets :

```sh
claude --permission-mode default
```

Puis demandez-lui de lancer une commande, par exemple : « crée un fichier vide avec touch ».

1. Dans volee, la ligne du haut nomme cet agent.
2. `M` ouvre Messages, où tout ce qui vous attend est réuni. Sa demande y est, avec la commande
   telle qu'elle est.
3. `1` choisit *Allow, this time only* (autoriser cette fois seulement), `2` choisit *Deny*
   (refuser). Rien ne part encore.
4. `↵` envoie. Pendant cinq secondes, `u` reprend votre réponse.

Messages est un raccourci, pas un passage obligé. L'agent pose la question en même temps dans sa
conversation : ici, dans le terminal où vous l'avez lancé. Répondez où vous voulez : la première
réponse compte. Pour un agent lancé depuis volee, `↵` ouvre cette conversation, et `i` permet d'y
répondre.

## Confier un travail à un agent

Tapez `espace`, `a`, `w`. Dites ce que vous voulez, avec vos mots, et vérifiez le projet. volee
trouve un nom et montre la commande sous **WILL RUN** (ce qui va être lancé). `↵` la lance.

L'agent travaille sur une copie séparée de votre projet : vos propres fichiers ne bougent pas.
Il s'ouvre dans volee. S'il demande si vous faites confiance au dossier, répondez là. Revenez lui
parler quand vous voulez, avec `↵` puis `i`.

Commencez petit : « ajoute une ligne sur l'installation dans le README, et fais un commit ».

Un seul agent suffit pour commencer. Le jour où vous en voudrez plusieurs, [les rôles](roles.md)
(en anglais) disent qui fait quoi.

## Lire son travail, puis fusionner

Quand l'agent a fait son commit et s'arrête, la ligne du haut dit `1 to read` (1 à lire). `M`
le range sous **TO READ**. `1`, *Merge it* (le fusionner), puis `↵` ouvre d'abord son travail :
rien n'est encore fusionné. Vous voyez :

- Le résumé, le risque estimé, les fichiers.
- **Ce qui reste à faire** : une étape oubliée, des tests en échec ou que personne n'a lancés.
- `d` montre les changements. `f` demande une correction, avec vos mots.

**Le projet est chez un hébergeur de code ?** Son travail y entre par une pull request, et un agent
lancé par volee ne pousse rien de lui-même. Tapez `w` et demandez-lui : « pousse ta branche et
ouvre une pull request ». Si l'hébergeur n'est pas GitHub, [vous fusionnez ensuite
là-bas](code-hosts.md#hosted-elsewhere) (en anglais).

Quand le résultat vous convient, `m`, puis `y`. volee fusionne exactement ce que vous avez lu,
et n'efface aucune branche.

## Si vous vous arrêtez là

`q` ferme l'écran. Vos agents continuent, et `volee` le rouvre.

Pour retirer les lignes de volee des réglages de votre agent : `volee agents remove`. Pour
enlever aussi le reste : [Tout enlever](security.md#tout-enlever).

**Ensuite :** [Est-ce sans danger ?](security.md) dit ce que volee lit, écrit et envoie.
