---
title: Est-ce sans danger ?
description: Ce que volee lit, écrit et envoie, ce qu'il ne fait jamais, et ce qu'il ne peut pas empêcher.
---

Vous êtes pressé ? Lisez le tableau. Et vous pouvez toujours [tout
enlever](#tout-enlever). Cette page parle de volee avec Claude Code, l'agent qu'il prend en
charge aujourd'hui.

## En bref

| Votre question | La réponse |
| --- | --- |
| Peut-il autoriser une commande sans moi ? | **Non.** Un silence ne vaut jamais un oui, et volee refuse un agent qui essaie |
| Envoie-t-il mon code quelque part ? | **Oui, à Anthropic, avec votre propre compte Claude.** Sans qu'on le lui demande : le début de la tâche de chaque agent. Les changements eux-mêmes, si la relecture automatique est activée, **et elle l'est si vous avez quitté le premier démarrage avant de choisir**. Jamais à nous : volee n'a pas de serveur |
| Peut-il fusionner sans moi ? | **Pas de lui-même, sauf si vous l'activez**, projet par projet. Ensuite, les changements à faible risque, ou plus si vos propres règles le disent ; jamais un changement classé à haut risque. Il n'attend pas les vérifications de votre [hébergeur de code](../../reference/code-hosts.md) (en anglais) : avant d'activer cette fusion, rendez-les obligatoires chez lui, pour la branche où vous fusionnez |
| Un agent peut-il fusionner ? | **Oui, un « lead »** : un agent que vous avez mis à la tête des autres, pour leur travail seulement. Il a pour consigne de ne le faire que si vous le demandez, et volee ne peut pas vérifier que vous l'avez demandé |
| Quelqu'un sur le réseau peut-il l'atteindre ? | **Non.** Il n'écoute que sur votre machine |
| Arrête-t-il un agent qui dérape ? | **Non.** volee n'est pas un bac à sable. Voir [ce qu'il ne peut pas empêcher](#ce-que-volee-ne-peut-pas-empêcher) |

**Si vous ne répondez pas, rien n'est décidé**, sauf si vous laissez un lead répondre aux
questions à votre place : c'est désactivé, et cela ne vaut jamais pour une autorisation.
L'agent pose aussi la question dans son propre terminal, et continue de la poser là si volee s'arrête ou tombe en
panne.

*Pour vérifier : quand un agent attend une autorisation, lancez `volee daemon stop`. Cette commande
arrête le daemon, la partie de volee qui écoute en arrière-plan. La demande est toujours dans le terminal
de l'agent.*

## Ce qui sort de votre machine

volee n'a pas de compte, ne mesure pas votre usage et ne cherche pas de mise à jour.
Mais il lance trois programmes qui vont sur le réseau avec vos identifiants :
`claude`, `gh` et `git`.

| Ce qui part | Quand | Pour l'arrêter |
| --- | --- | --- |
| **Vers Anthropic :** le début de la tâche d'un agent, pour écrire la ligne qui dit à quoi il sert | **Activé.** Une fois par agent, puis si sa tâche change | `descriptions`, plus bas |
| **Vers Anthropic :** les changements d'un travail fini, pour une relecture par une deuxième IA | Quand vous la demandez. D'elle-même si vous avez coché ce choix la première fois, **ou si vous avez passé cette question** : elle est activée tant que vous n'avez pas choisi | *automatic review*, dans les réglages |
| **Vers Anthropic :** un compte rendu, un message, votre avis ou la tâche suivante, à un agent au repos | Quand un agent sous ses ordres finit ou pose une question, quand quelqu'un lui écrit, quand vous répondez | *reports*, dans les réglages, pour les comptes rendus seulement |
| **Vers Anthropic :** les noms et emplacements de vos projets, et des fichiers comme leur README | Seulement si vous acceptez de l'aide la première fois | Dites non : vous faites la même chose à la main |
| **Vers GitHub :** des questions sur vos pull requests, et la fusion de l'une d'elles | Pendant que des agents travaillent sur des branches ; quand vous fusionnez | Sans `gh`, rien n'y part, et volee ne peut pas fusionner un projet qui est sur GitHub. [Chez un autre hébergeur](../../reference/code-hosts.md) (en anglais), il ne fusionne jamais |
| **Vers l'hébergeur de votre projet :** un `git fetch`, et la liste de ses étiquettes | Avant que volee lance un agent ; pendant qu'une mission, un but et ses agents, prépare une version | Pas de réglage |

Tout ce qui part vers Anthropic compte dans votre quota Claude. Une description est un
appel court à un petit modèle ; une relecture lit tout le changement. Quand vous changez le
modèle d'un agent, toute sa conversation est envoyée de nouveau, une seule fois : plus elle est
longue, plus cela utilise de quota.

La relecture et les comptes rendus sont dans les réglages de volee : tapez `,`. Le changement compte
tout de suite. Les descriptions se coupent dans `~/.config/volee/config.lua`, puis avec `volee
daemon stop`. Ce que dit ce fichier l'emporte toujours, et les trois peuvent y être écrits :

```lua
return {
  descriptions = { model = false },
  review = { auto = false },
  reports = { wake = false },
}
```

volee ne lance jamais `git push`. Vos agents le peuvent, comme ils le pourraient
sans volee.

## Ce qu'il lit et ce qu'il écrit

**Il lit** ce que vos agents lui signalent (vos demandes, leurs commandes et les fichiers
qu'ils touchent), l'historique que Claude Code garde de chaque session, vos projets
avec `git`, et la liste des programmes ouverts. Il lit l'écran d'un agent seulement tant
que cet écran est ouvert dans volee.

**Il écrit :**

| Où | Quoi |
| --- | --- |
| `~/.claude/settings.json` | Ses propres lignes, quand vous le dites. Le reste est gardé. Il ne fait pas de copie de secours ; pour en avoir une : `cp ~/.claude/settings.json ~/.claude/settings.json.bak` |
| `~/.config/volee` | Ce que vous choisissez dans volee, et un `config.lua` à remplir, s'il n'y en a pas. Il ne change jamais le vôtre |
| `~/.local/state/volee/daemon` | Sa mémoire. **Elle contient vos demandes et les commandes de vos agents, non chiffrées.** Seul votre utilisateur peut l'ouvrir |
| `.claude/worktrees`, dans vos projets | Les copies où travaillent les agents, chacune avec sa branche |

**Vos secrets locaux peuvent arriver dans la copie d'un agent.** Elle reçoit des
fichiers que git ignore : ceux que votre projet liste dans `.worktreeinclude`, sans
question, et ceux que vous cochez, comme `.env.local`. L'agent peut les lire. volee
refuse ceux dont le **nom** évoque la production, une clé ou un certificat ; il ne
regarde pas le contenu.

Le détail de sa mémoire est effacé au bout de 14 jours. [Ce qu'il garde, et combien de
temps](../reference/promises.md#ce-quil-garde-et-combien-de-temps)

*Pour vérifier : `volee agents setup --dry-run` dit ce qui serait écrit.*

## Ce que volee ne peut pas empêcher

- **Un agent qui fait des dégâts avec ce qu'il a le droit de faire.** Ce sont
  ses propres autorisations qui en décident. Dans un
  [mode](../../reference/agents.md#permission-modes) (en anglais) qui les accorde sans demander, comme
  `auto` dans Claude Code, volee ne voit passer aucune demande.
- **Un agent qui en lance d'autres.** N'importe quel agent peut en lancer un avec volee,
  et cela dépense votre quota. Aucun réglage ne l'empêche aujourd'hui. Ceux qui distribuent
  le travail ont pour consigne de ne pas dépasser trois agents à la fois sans votre oui ;
  volee ne le vérifie pas.
- **Un agent qui contourne un refus.** Votre non arrête cette demande-là. Il peut essayer
  autre chose.
- **Un programme fait pour tromper.** S'il tourne sous votre nom, il peut se faire passer
  pour vous.
- **Une relecture qui laisse passer une erreur.** C'est un avis. Le niveau de risque
  aussi, qui suit des règles simples : la taille du changement, les fichiers touchés.
- **Une version falsifiée.** L'installeur vérifie que le fichier est arrivé entier, si votre
  machine a `sha256sum`. Les versions ne sont pas signées.

volee est jeune (avant la 1.0), et seule sa dernière version reçoit les correctifs de
sécurité. Vous avez trouvé un problème ?
[Signalez-le en privé](https://github.com/volee-org/volee/security/advisories/new) (en
anglais).

## Ce qu'il ne fait jamais, et les exceptions

- **Il ne lance pas de nouvel agent de sa propre initiative.** Il peut en réveiller un qui
  existe. Pour changer les réglages d'un agent, il doit l'arrêter, puis le relancer : il le fait quand
  vous le demandez. Un lead peut le demander aussi, pour le modèle et l'effort (le temps que l'agent
  passe à réfléchir). Et il lance `claude` un court moment, sans ses
  outils d'édition, pour écrire une description ou une relecture.
- **Il ne tape jamais rien dans un agent.** Sauf vos propres touches, une fois que vous
  avez choisi d'écrire dans sa conversation. L'ouvrir, c'est seulement la lire.
- **Il n'exécute jamais une commande qu'il propose.** Il l'écrit ; vous appuyez sur
  Entrée.
- **Il ne prépare jamais un projet sans votre oui**, par exemple pour installer ses
  paquets. Vous acceptez des commandes exactes, pas tout ce qu'elles peuvent faire.
- **Il ne supprime jamais une copie de force.** Ce qui n'est pas enregistré dans git la
  retient. Les fichiers que git ignore aussi, sauf si vous acceptez de les perdre, ou si
  une compilation les refait : volee cherche le fichier qui le montre, comme `Cargo.toml` à
  côté de `target`. **Ce que vous mettez vous-même dans un tel dossier part avec lui** : n'y
  rangez rien à vous.
- **Il ne supprime jamais une branche chez votre hébergeur de code.** Sur votre machine, il supprime les
  siennes : quand il est prouvé que leur travail est dans la base, la branche où vous
  fusionnez, ou quand personne ne s'en est servi.
- **Il ne coupe jamais un agent de force.** Il lui demande de quitter, et seulement quand vous le dites,
  sauf dans quatre cas où il ne vous demande rien : une copie que Claude Code a démarrée par erreur ; un
  agent dont le travail est livré, quand celui au-dessus de lui le dit ; un agent dont le lead change le
  modèle ou l'effort, qui revient dans la même conversation ; et une mission qu'un lead clôt, avec ses
  agents et les programmes qu'ils ont laissés.

[Chaque promesse en détail](../reference/promises.md)

## Qui peut dire oui

volee regarde quel programme s'adresse à lui. En cas de doute, il ne le prend pas pour
vous.

- **Vous seul** autorisez une commande, changez ce qu'un agent a le droit de faire, et donnez un avis.
- **Un lead aussi**, pour les agents sous ses ordres, peut fusionner, clore une mission, et changer un
  modèle ou un effort. Il ne répond à leurs questions que si vous l'avez activé. Son oui vaut alors le
  vôtre, même pour publier.
- **N'importe quel agent** peut en lancer un autre.

Vous pouvez vous passer de lead. Le tableau complet :
[Travailler avec un lead](../../guides/work-with-a-lead.md#what-a-lead-may-do-in-your-place) (en anglais).

## Tout enlever

Dans cet ordre : la première commande a besoin que volee soit encore là. Si `command -v volee` montre un
autre endroit que `~/.local/bin/volee`, mettez-le après `rm`.

```sh
volee agents remove          # ses lignes dans les réglages de votre agent
volee daemon uninstall       # seulement si vous le faisiez démarrer avec l'ordinateur
volee daemon stop
rm ~/.local/bin/volee
rm -r ~/.config/volee ~/.local/state/volee/daemon
```

Si vous aviez relié un seul projet, lancez d'abord
`volee agents remove --project <son dossier>`. L'installeur laisse aussi une ligne dans les
fichiers de votre shell, et quelques petits fichiers. Vous avez peut-être aussi ajouté le fichier qui
complète les commandes avec tab :

<details><summary>Enlever ce que l'installeur et la complétion ont laissé</summary>

Dans `.profile`, `.bashrc`, `.bash_profile`, `.bash_login`, `.zshrc` ou `.zshenv`, effacez
la ligne qui parle de `volee-cli`. Puis :

```sh
rm -r ~/.config/volee-cli
rm -f ~/.config/fish/conf.d/volee-cli.env.fish
```

Le fichier de complétion, si vous en avez fait un, est là où vous l'avez écrit. Avec [nos
commandes](../../start/installation.md#complete-the-commands-with-tab) (en anglais) :

```sh
rm -f ~/.config/fish/completions/volee.fish
rm -f ~/.local/share/bash-completion/completions/volee
rm -f "${fpath[1]}/_volee"   # dans zsh seulement
```

</details>

**Ce qui reste, parce que c'est à vous :** vos projets, les copies où des agents ont
travaillé et leurs branches, les sessions de vos agents, et les agents encore ouverts.

**Pour vérifier, avant les `rm` :** `volee agents status` dit `claude: found, missing`.
*Found* : Claude Code est là. *Missing* : les lignes de volee ne sont plus dans ses réglages.
