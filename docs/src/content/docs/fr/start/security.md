---
title: Est-ce sans danger ?
description: Ce que volee lit, écrit et envoie, ce qu'il ne fait jamais, et ce qu'il ne peut pas empêcher.
---

Vous êtes pressé ? Lisez le tableau. Et vous pouvez toujours [tout enlever](#tout-enlever).
Cette page parle de volee utilisé avec Claude Code.

## En bref

| Votre question | La réponse |
| --- | --- |
| Peut-il autoriser une commande sans moi ? | **Non.** Votre silence ne vaut jamais un oui, et volee refuse un agent qui essaie |
| Envoie-t-il mon code quelque part ? | **Oui, à Anthropic, avec votre propre compte Claude.** De lui-même, il envoie le début de la tâche de chaque agent. Il envoie aussi les changements si la relecture automatique est activée, **et elle l'est si vous avez quitté le premier démarrage avant de choisir**. Il ne nous envoie rien : nous n'avons aucun serveur |
| Peut-il fusionner sans moi ? | **Seulement si vous l'activez**, projet par projet. Il fusionne alors les changements à faible risque, ou davantage si vos règles le permettent, mais jamais un changement à haut risque. Il n'attend pas les vérifications de votre [hébergeur de code](../reference/code-hosts.md) : avant d'activer cette fusion, rendez-les obligatoires chez lui, pour la branche où vous fusionnez |
| Un agent peut-il fusionner ? | **Oui, un « lead »** : un agent que vous avez mis à la tête des autres, pour leur travail seulement. Ses consignes lui disent de ne le faire que si vous le demandez, mais volee ne peut pas vérifier que vous l'avez demandé |
| Quelqu'un sur le réseau peut-il l'atteindre ? | **Non.** Il n'écoute que sur votre machine |
| Arrête-t-il un agent qui dérape ? | **Non.** volee n'est pas un bac à sable. Voir [ce qu'il ne peut pas empêcher](#ce-que-volee-ne-peut-pas-empêcher) |

**Tant que vous ne répondez pas, rien n'est décidé.** Il y a une exception : vous pouvez laisser un
lead répondre aux questions à votre place. C'est désactivé au départ, et il ne peut jamais donner une
autorisation. L'agent pose aussi la question dans son propre terminal, et elle y reste si volee
s'arrête ou tombe en panne.

*Pour vérifier : pendant qu'un agent attend une autorisation, lancez `volee daemon stop`. Cette commande
arrête le daemon, la partie de volee qui écoute en arrière-plan. La demande est toujours dans le terminal
de l'agent.*

## Ce qui sort de votre machine

volee n'a pas de compte, ne mesure pas votre usage et ne cherche pas de mise à jour.
Mais il lance trois programmes qui vont sur le réseau avec vos identifiants :
`claude`, `gh` et `git`.

| Ce qui part | Quand | Pour l'arrêter |
| --- | --- | --- |
| **Vers Anthropic :** le début de la tâche d'un agent, pour écrire la ligne qui dit à quoi il sert | **Activé au départ.** Une fois par agent, puis de nouveau si sa tâche change | `descriptions`, plus bas |
| **Vers Anthropic :** les changements d'un travail fini, pour une relecture par une deuxième IA | Quand vous la demandez. Automatiquement si vous l'avez cochée la première fois, **ou si vous avez sauté cette question** : elle est activée tant que vous n'avez pas choisi | *automatic review*, dans les réglages |
| **Vers Anthropic :** un compte rendu, un message, votre avis ou la tâche suivante, à un agent au repos | Quand un agent placé sous le sien finit ou pose une question, quand quelqu'un lui écrit, quand vous répondez | *reports*, dans les réglages, pour les comptes rendus seulement |
| **Vers Anthropic :** les noms et emplacements de vos projets, et des fichiers comme leur README | Seulement si vous acceptez de l'aide au premier démarrage | Dites non et choisissez vos projets à la main |
| **Vers GitHub :** des questions sur vos pull requests, et la demande d'en fusionner une | Pendant que des agents travaillent sur des branches ; quand vous fusionnez | Sans `gh`, rien n'y part, mais volee ne peut pas fusionner dans un projet hébergé sur GitHub. [Chez un autre hébergeur](../reference/code-hosts.md), il ne fusionne jamais |
| **Vers l'hébergeur de votre projet :** un `git fetch`, et la liste de ses étiquettes | Avant que volee lance un agent ; pendant qu'une mission (un objectif et ses agents) prépare une version | Aucun réglage ne l'arrête |

Tout ce qui part vers Anthropic compte dans votre quota Claude. Une description est un
appel court à un petit modèle, alors qu'une relecture lit tout le changement. Quand vous changez le
modèle d'un agent, toute sa conversation est renvoyée, une seule fois : plus elle est
longue, plus elle utilise de quota.

La relecture et les comptes rendus se règlent dans volee : tapez `,`. Le changement prend effet
immédiatement. Les descriptions se désactivent dans `~/.config/volee/config.lua` ; lancez ensuite `volee
daemon stop`. Ce fichier l'emporte toujours, et vous pouvez y régler les trois :

```lua
return {
  descriptions = { model = false },
  review = { auto = false },
  reports = { wake = false },
}
```

volee ne lance jamais `git push`. Vos agents, eux, le peuvent, comme sans volee.

## Ce qu'il lit et ce qu'il écrit

**Il lit** ce que vos agents lui signalent (vos demandes, leurs commandes et les fichiers
qu'ils touchent), l'historique que Claude Code garde de chaque session, vos projets
avec `git`, et la liste des processus en cours. Il ne lit l'écran d'un agent que pendant que vous
l'avez ouvert dans volee.

**Il écrit :**

| Où | Quoi |
| --- | --- |
| `~/.claude/settings.json` | Ses propres lignes, si vous l'acceptez. Il garde tout le reste, mais ne fait pas de copie de secours. Pour en avoir une : `cp ~/.claude/settings.json ~/.claude/settings.json.bak` |
| `~/.config/volee` | Ce que vous choisissez dans volee, et un `config.lua` à compléter, si vous n'en avez pas. Il ne modifie jamais le vôtre |
| `~/.local/state/volee/daemon` | Sa mémoire. **Elle contient vos demandes et les commandes de vos agents, non chiffrées.** Seul votre utilisateur peut l'ouvrir |
| `.claude/worktrees`, dans vos projets | Les copies où travaillent les agents, chacune avec sa branche |

**Vos secrets locaux peuvent arriver dans la copie d'un agent.** Elle reçoit des
fichiers que git ignore : ceux que votre projet liste dans `.worktreeinclude`, sans
poser de question, et ceux que vous cochez, comme `.env.local`. L'agent peut les lire. volee
refuse ceux dont le **nom** évoque la production, une clé ou un certificat, mais il ne
regarde pas leur contenu.

La mémoire détaillée est effacée au bout de 14 jours. [Ce qu'il garde, et combien de
temps](../reference/promises.md#ce-quil-garde-et-combien-de-temps)

*Pour vérifier : `volee agents setup --dry-run` dit ce qui serait écrit.*

## Ce que volee ne peut pas empêcher

- **Un agent qui fait des dégâts sans dépasser ses droits.** Ce sont
  ses propres autorisations qui les fixent. Dans un
  [mode](../reference/agents.md#les-modes-dautorisation) qui les accorde sans demander, comme
  `auto` dans Claude Code, volee ne voit aucune demande.
- **Un agent qui en lance d'autres.** N'importe quel agent peut en lancer un avec volee,
  et cela dépense votre quota. Aucun réglage ne l'empêche aujourd'hui. Les agents qui distribuent
  le travail ont une consigne, pas plus de trois agents à la fois sans votre accord, mais
  volee ne vérifie pas qu'ils la suivent.
- **Un agent qui contourne un refus.** Votre refus arrête cette demande-là. L'agent peut
  essayer autre chose.
- **Un programme fait pour tromper.** S'il s'exécute avec votre compte utilisateur, il
  peut se faire passer pour vous.
- **Une relecture qui laisse passer une erreur.** Elle ne donne qu'un avis. Le niveau de risque
  aussi : il suit des règles simples, comme la taille du changement et les fichiers touchés.
- **Une version falsifiée.** L'installeur vérifie que le fichier est arrivé entier, si votre
  machine a `sha256sum`. Les versions ne sont pas signées.

volee est un programme jeune, avant la 1.0, et seule sa dernière version reçoit des correctifs de
sécurité. Vous avez trouvé un problème ?
[Signalez-le en privé](https://github.com/volee-org/volee/security/advisories/new) (en
anglais).

## Ce qu'il ne fait jamais, et les exceptions

- **Il ne lance pas de nouvel agent de sa propre initiative.** Il peut en réveiller un qui
  existe déjà. Pour changer les réglages d'un agent, il doit l'arrêter puis le relancer : il le fait
  quand vous le demandez, ou quand un lead le demande, pour le modèle et l'effort seulement (le temps que
  l'agent passe à réfléchir). Enfin, il lance `claude` un court moment, sans ses outils d'édition, pour
  écrire une description ou une relecture.
- **Il ne tape jamais rien dans la conversation d'un agent.** Seules vos propres touches y écrivent, une
  fois que vous avez choisi d'écrire. L'ouvrir permet seulement de la lire. Un
  message que vous lui envoyez, ou le compte rendu d'un autre agent, n'est pas tapé : volee le remet à
  Claude Code, et ce que vous aviez commencé à écrire à l'agent reste tel quel.
- **Il n'exécute jamais une commande qu'il propose.** Il l'écrit, et c'est vous qui appuyez sur
  Entrée.
- **Il ne prépare jamais un projet sans votre accord**, par exemple pour installer ses
  paquets. Vous acceptez des commandes précises ; volee ne sait pas tout ce qu'elles peuvent faire.
- **Il ne supprime jamais une copie de force.** S'il y reste du travail qui n'est pas dans
  un commit, il la garde. S'il y reste des fichiers que git ignore, il la garde aussi, sauf si vous
  acceptez de les perdre, ou si une compilation les refait : `Cargo.toml` à côté de `target`, par
  exemple, le lui montre. **Un fichier à vous, placé dans un tel dossier, est supprimé avec lui** : n'y
  mettez rien de personnel.
- **Il ne supprime jamais une branche chez votre hébergeur de code.** Sur votre machine, il supprime celles
  qu'il a créées : quand leur travail est bien dans la branche de destination, preuve à l'appui, ou quand
  personne ne s'en est servi.
- **Il ne coupe jamais un agent de force.** Il lui demande de quitter, et seulement sur votre ordre.
  Dans quatre cas, il le fait sans vous demander : une copie d'une session, que Claude Code a démarrée par
  erreur ; un agent dont le travail est livré, quand l'agent qui le dirige le dit ; un agent dont le lead
  change le modèle ou l'effort, et qui reprend la même conversation ; et une mission qu'un lead clôt, avec
  ses agents et les programmes qu'ils ont laissés.

[Chaque promesse en détail](../reference/promises.md)

## Qui peut dire oui

volee regarde quel programme s'adresse à lui. En cas de doute, il considère que ce n'est pas
vous.

- **Vous seul** pouvez autoriser une commande, changer ce qu'un agent a le droit de faire ou donner un
  avis.
- **Un lead** peut, pour les agents sous ses ordres, fusionner, clore une mission et changer un modèle ou un
  effort. Il n'autorise jamais une commande. Il ne répond à leurs questions que si vous l'avez permis :
  son oui vaut alors le vôtre, même pour publier.
- **N'importe quel agent** peut en lancer un autre.

Vous pouvez vous passer de lead. Le tableau complet :
[Travailler avec un lead](../guides/work-with-a-lead.md#ce-quun-lead-peut-faire-à-votre-place).

## Tout enlever

Retirez d'abord les lignes de volee des réglages de votre agent, tant que volee est encore là, et
vérifiez qu'elles n'y sont plus :

```sh
volee agents remove
volee agents status
```

La seconde commande dit `claude: found, missing`. *Found* (trouvé) : Claude Code est là. *Missing*
(absent) : les lignes de volee ne sont plus dans ses réglages. Si vous n'aviez relié qu'un seul projet,
lancez aussi `volee agents remove --project <son dossier>`.

Ensuite, arrêtez volee et supprimez-le. Si `command -v volee` montre un autre endroit que
`~/.local/bin/volee`, mettez cet endroit après le premier `rm`.

```sh
volee daemon uninstall       # seulement si vous le faisiez démarrer avec l'ordinateur
volee daemon stop
rm ~/.local/bin/volee
rm -r ~/.config/volee ~/.local/state/volee/daemon
```

L'installeur laisse aussi une ligne dans les fichiers de votre shell et quelques petits fichiers. Et
vous avez peut-être ajouté le fichier qui complète les commandes avec tab :

<details><summary>Enlever ce que l'installeur et la complétion ont laissé</summary>

Dans `.profile`, `.bashrc`, `.bash_profile`, `.bash_login`, `.zshrc` ou `.zshenv`, effacez
la ligne qui parle de `volee-cli`. Puis :

```sh
rm -r ~/.config/volee-cli
rm -f ~/.config/fish/conf.d/volee-cli.env.fish
```

Le fichier de complétion, si vous en avez fait un, est là où vous l'avez écrit. Avec [nos
commandes](installation.md#compléter-les-commandes-avec-tab) :

```sh
rm -f ~/.config/fish/completions/volee.fish
rm -f ~/.local/share/bash-completion/completions/volee
rm -f "${fpath[1]}/_volee"   # dans zsh seulement
```

</details>

**Ce qui reste, parce que c'est à vous :** vos projets, les copies où des agents ont
travaillé et leurs branches, les sessions de vos agents, et les agents encore ouverts.
