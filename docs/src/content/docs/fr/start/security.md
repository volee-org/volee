---
title: Est-ce sans danger ?
description: Ce que volee lit, écrit et envoie, ce qu'il ne fait jamais, et ce qu'il ne peut pas empêcher.
---

Vous êtes pressé ? Lisez le tableau. Et vous pouvez toujours [tout enlever](#tout-enlever).
Cette page parle de volee utilisé avec Claude Code.

Une version plus ancienne, de la 0.19.0 à la 0.33.0, avec la relecture par IA :
[mettez à jour](#de-la-0190-à-la-0330-mettez-à-jour-si-vous-utilisez-la-relecture-par-ia).

## En bref

| Votre question | La réponse |
| --- | --- |
| Peut-il autoriser une commande sans moi ? | **Non.** Votre silence ne vaut jamais un oui, et si un agent essaie de répondre à votre place, volee refuse |
| Envoie-t-il mon code quelque part ? | **Oui, à Anthropic, avec votre propre compte Claude.** Sans vous le demander, il envoie le début de la tâche de chaque agent. Il envoie aussi les changements quand vous demandez une relecture par IA ou une explication, ou à chaque fois si vous avez activé la relecture automatique : sur une installation neuve, elle est désactivée tant que vous ne l'avez pas choisie. À nous, il n'envoie rien : nous n'avons aucun serveur |
| Peut-il fusionner sans moi ? | **Seulement si vous l'activez**, projet par projet. Il fusionne alors les changements à faible risque, ou davantage si vos règles le permettent, mais jamais un changement à haut risque. Il attend les vérifications de la pull request chez votre [hébergeur de code](../reference/code-hosts.md), et la fusion est refusée quand l'une échoue ou ne peut pas être lue. Une vérification qui apparaît plus d'une minute après la réussite des autres n'est pas attendue, sauf si elle est obligatoire là-bas : rendez obligatoires celles qui comptent, pour la branche où vous fusionnez |
| Un agent peut-il fusionner ? | **Oui, un « lead »**, c'est-à-dire un agent qui parle avec vous et suit tout. Il ne peut fusionner que le travail sous ses ordres. Sa consigne est d'attendre que vous le demandiez, mais volee ne peut pas vérifier que vous l'avez fait |
| Quelqu'un sur le réseau peut-il l'atteindre ? | **Non.** Il n'écoute que sur votre machine |
| Arrête-t-il un agent qui dérape ? | **Non.** volee n'est pas un bac à sable. Voir [ce qu'il ne peut pas empêcher](#ce-que-volee-ne-peut-pas-empêcher) |

**Tant que vous ne répondez pas, rien n'est décidé.** Il y a une exception, désactivée au départ : vous
pouvez laisser un lead répondre aux questions à votre place. Même alors, il ne peut pas donner une
autorisation. L'agent pose aussi la question dans son propre terminal : si volee s'arrête ou tombe en
panne, elle est toujours là.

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
| **Vers Anthropic :** les changements d'un travail fini, pour une relecture ou une explication par une deuxième IA | Quand vous la demandez. Toute seule seulement si vous l'avez activée : sur une installation neuve, la relecture est désactivée tant que vous ne l'avez pas choisie, et une explication n'est écrite que sur une touche. Une installation plus ancienne que la 0.31.0 garde la relecture activée | *automatic review* et *explanation of a change*, dans les réglages |
| **Vers Anthropic :** un compte rendu, un message, votre avis ou l'action suivante, à un agent au repos | Quand un agent qu'il dirige finit ou pose une question, quand quelqu'un lui écrit, quand vous répondez | *reports*, dans les réglages, pour les comptes rendus seulement |
| **Vers Anthropic :** les noms et emplacements de vos projets, et ce qu'ouvre l'IA du premier démarrage : les fichiers qui décrivent un projet, comme son README. [Un hook de volee lui refuse le reste](#ce-que-peuvent-faire-les-sessions-dia-de-volee) | Seulement si vous acceptez [de l'aide au premier démarrage](first-start.md#3-une-ia-complète-la-liste-si-vous-le-voulez) | Tapez `m` sur cet écran : vous choisissez vos projets à la main, sans IA |
| **Vers GitHub :** des questions sur vos pull requests, et la demande d'en fusionner une | Pendant que des agents travaillent sur des branches ; quand vous fusionnez | Sans `gh`, rien n'y part, mais volee ne peut pas fusionner un projet hébergé sur GitHub. [Chez un autre hébergeur](../reference/code-hosts.md), il ne fusionne jamais |
| **Vers l'hébergeur de votre projet :** un `git fetch`, et la liste de ses étiquettes | Avant que volee lance un agent ; pendant qu'une mission (un objectif et ses agents) prépare une version | Aucun réglage ne l'arrête |

Tout ce qui part vers Anthropic compte dans votre quota Claude. La ligne qui décrit un agent
demande un appel court à un petit modèle ; une relecture ou une explication lit tout le changement, et volee dit ce que coûte une explication avant que vous la demandiez. Quand vous changez le
modèle d'un agent, toute sa conversation est renvoyée, une seule fois : plus elle est
longue, plus elle utilise de quota.

La relecture et les comptes rendus se règlent dans volee : tapez `,`. Le changement prend effet
immédiatement. Les descriptions se désactivent dans `~/.config/volee/config.lua` ; lancez ensuite `volee
daemon stop`. Vous pouvez y régler les trois. Ce que vous choisissez dans volee l'emporte
sur sa ligne : les deux sont affichés, `r` revient au fichier, et volee n'écrit jamais ce fichier.

```lua
return {
  descriptions = { model = false },
  review = { auto = false },
  reports = { wake = false },
}
```

volee ne lance jamais `git push`. Vos agents peuvent le faire, comme ils le pouvaient sans volee.

## Ce que peuvent faire les sessions d'IA de volee

volee lance lui-même des sessions Claude Code pour trois choses. Ce qu'elles lisent part chez Anthropic.

- **La relecture et l'explication d'un changement.** Depuis la 0.34.0, c'est une seule sorte de session, et elle ne
  fait que lire : trois outils (`Read`, `Grep`, `Glob`), pas de shell, aucun outil qui écrit, aucun outil réseau,
  aucun outil d'un serveur MCP, les hooks désactivés, et un plafond à son coût. volee lit lui-même les commits et le diff
  et les donne dans la demande, comme des données écrites par d'autres. Seuls vos propres réglages Claude Code sont
  chargés, jamais ceux de la copie qu'elle lit, et les consignes du projet sont celles de la branche où vous
  fusionnez. Elle ne lance pas vos tests.
  - Qu'elle ne puisse pas lire hors de la copie qu'elle relit est mesuré sur Claude Code 2.1.358. Aucune option de
    Claude Code ne le promet.
  - Les serveurs MCP de votre compte sont listés à la session. Ils n'ont pas été appelés en deux essais.
  - Un ordre glissé dans un diff n'a pas été suivi pendant les essais. C'est une mesure, pas une garantie.
- **L'IA du premier démarrage, si vous l'acceptez.** Depuis la 0.32.0, elle a quatre outils et aucun serveur MCP, et
  un hook de volee juge chacun de ses appels d'outil avant que vos propres réglages soient lus. Elle liste des
  dossiers, lit les fichiers qui décrivent un projet sous votre dossier personnel (`README*`, `CLAUDE.md`,
  `AGENTS.md`, `GEMINI.md`, `.git/HEAD`, `package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod`) et lance deux
  commandes de volee. Tout le reste lui est refusé, et un hook qui échoue refuse.
  - Elle voit quand même les noms de vos fichiers et dossiers, et elle lit ces fichiers en entier.
  - Des réglages imposés par une organisation peuvent désactiver les hooks.
  - `m` sur cet écran fait l'étape sans IA.
- **La ligne qui dit à quoi sert un agent.** Un appel court à un petit modèle, sans outil.

## Ce qu'il lit et ce qu'il écrit

**Il lit** ce que vos agents lui signalent (vos demandes, leurs commandes et les fichiers
qu'ils touchent), l'historique que Claude Code garde de chaque session, vos projets
avec `git`, et la liste des programmes en cours. Il ne lit l'écran d'un agent que pendant que vous
avez cet agent ouvert dans volee.

**Il écrit :**

- `~/.claude/settings.json` : ses propres lignes, si vous l'acceptez. Il garde tout le reste, mais ne fait pas de copie de secours. Pour en avoir une : `cp ~/.claude/settings.json ~/.claude/settings.json.bak`
- `~/.config/volee` : ce que vous choisissez dans volee, et un `config.lua` à compléter, si vous n'en avez pas. Il ne modifie jamais le vôtre.
- `~/.local/state/volee/daemon` : sa mémoire. **Elle contient vos demandes et les commandes de vos agents, non chiffrées.** Seul votre utilisateur peut l'ouvrir.
- `.claude/worktrees`, dans vos projets : les copies où travaillent les agents, chacune avec sa branche.

**Vos secrets locaux peuvent arriver dans la copie d'un agent**, et l'agent peut alors les lire. Des
fichiers que git ignore y arrivent de deux façons :

- **vous les cochez**, un par un, comme `.env.local` ;
- **votre projet les liste** dans un fichier nommé `.worktreeinclude`. Ceux-là sont copiés sans que volee
  vous le demande : regardez ce fichier avant de lancer un agent dans un projet que vous ne connaissez pas.

volee refuse les fichiers dont le **nom** évoque la production, une clé ou un certificat. Il ne regarde
pas leur contenu.

La mémoire détaillée est effacée au bout de 14 jours. [Ce qu'il garde, et combien de
temps](../reference/promises.md#ce-quil-garde-et-combien-de-temps)

*Pour vérifier : `volee agents setup --dry-run` dit ce qui serait écrit.*

## Ce que volee ne peut pas empêcher

- **Un agent qui fait des dégâts sans dépasser ses droits.** Ces droits sont fixés par ses propres
  autorisations, pas par volee. Dans un
  [mode](../reference/agents.md#les-modes-dautorisation) qui les accorde sans demander, comme
  `auto` dans Claude Code, volee ne voit aucune demande. [Ce qui vous protège alors](../guides/who-does-what.md#ce-que-volee-ne-contrôle-pas)
- **Un agent qui en lance d'autres.** N'importe quel agent peut en lancer un avec volee,
  et cela dépense votre quota. Aucun réglage ne l'empêche aujourd'hui. Ceux qui distribuent le
  travail ont pour consigne de ne pas dépasser trois agents à la fois sans votre accord, mais volee ne
  vérifie pas qu'ils la suivent.
- **Un agent qui contourne un refus.** Votre refus arrête cette demande-là. L'agent peut
  essayer autre chose.
- **Un programme fait pour tromper.** S'il s'exécute avec votre compte utilisateur, il
  peut se faire passer pour vous.
- **Une relecture qui laisse passer une erreur.** Ce n'est qu'un avis. Le niveau de risque n'est
  qu'un avis, lui aussi : il suit des règles simples, comme la taille du changement et les fichiers touchés.
- **Un programme que nomme la configuration git d'un projet** : un surveillant de fichiers, un filtre, une commande
  ssh, un hook. git le lance quand volee lit l'état de ce projet, comme tout git le fait là. volee ne les désactive pas
  encore, sauf pour ce que lit la relecture. C'est une limite connue de la 0.34.0.
- **Une version falsifiée.** L'installeur vérifie que le fichier est arrivé entier, si votre
  machine a `sha256sum`. Les versions ne sont pas signées.

volee est [en bêta](what-volee-is.md#volee-est-en-bêta), et seule sa dernière version reçoit des
correctifs de sécurité. Vous avez trouvé un problème ?
[Signalez-le en privé](https://github.com/volee-org/volee/security/advisories/new) (en
anglais).

## Ce qu'il ne fait jamais, et les exceptions

- **Il ne lance pas de nouvel agent de sa propre initiative.** Il peut réveiller un agent qui existe
  déjà. Il peut aussi en arrêter un et le relancer, pour changer ses réglages : il le fait quand vous le
  demandez. Un lead peut le demander aussi, mais seulement pour le modèle et le niveau d'effort (le temps
  de réflexion). Enfin, volee lance `claude` un court moment, sans ses outils d'édition, pour écrire la
  ligne qui décrit un agent, pour relire un travail ou pour l'expliquer.
- **Il ne tape jamais rien dans la conversation d'un agent.** Seules vos propres touches y arrivent, et
  seulement après que vous avez choisi d'écrire : ouvrir une conversation permet de la lire, rien de plus.
  Un message que vous envoyez, ou le compte rendu d'un autre agent, n'est pas tapé non plus. volee le remet
  à Claude Code, et le texte que vous aviez commencé à écrire à l'agent reste tel quel.
- **Il n'exécute jamais une commande qu'il propose.** Il l'écrit, et c'est vous qui appuyez sur
  `entrée`.
- **Il ne prépare jamais un projet sans votre accord**, par exemple pour installer ses
  paquets. Vous acceptez des commandes précises, pas tout ce qu'elles pourraient faire.
- **Il ne supprime jamais une copie de force.** Il la garde s'il y reste un changement sans commit. Il la
  garde aussi s'il y reste des fichiers que git ignore, sauf si vous acceptez de les perdre, ou si une
  compilation peut les refaire. volee reconnaît un tel dossier à ce qui l'entoure : `target`, par exemple, à
  un `Cargo.toml` placé à côté. **Si vous mettez un fichier à vous dans un dossier de ce genre, il est
  supprimé avec** : n'y mettez rien de personnel.
- **Il ne supprime jamais une branche chez votre hébergeur de code.** Sur votre machine, il ne supprime que
  des branches qu'il a créées, dans trois cas : il a la preuve que leur travail est dans la branche où vous
  fusionnez ; il a la preuve que le travail d'un agent est dans la branche de sa mission ; ou personne ne
  s'en est servi.
- **Il n'arrête jamais un agent de force.** Il lui demande de se fermer, sur votre ordre. Dans quatre cas,
  il le fait sans vous le demander :
  - Claude Code a démarré par erreur une copie d'une session : volee arrête cette copie ;
  - le travail d'un agent est livré, et l'agent qui le dirige le dit : il est arrêté, avec les programmes qu'il a laissés ;
  - un lead change le modèle ou le niveau d'effort d'un agent, qui reprend ensuite la même conversation ;
  - un lead clôt une mission : ses agents sont arrêtés, avec les programmes qu'ils ont laissés.

[Chaque promesse en détail](../reference/promises.md)

## Qui peut dire oui

volee regarde quel programme s'adresse à lui. En cas de doute, il considère que ce n'est pas vous.

- **Vous seul** pouvez autoriser une commande, changer ce qu'un agent a le droit de faire ou donner un
  avis.
- **Un lead** peut fusionner le travail des agents sous ses ordres et changer leur modèle ou leur niveau d'effort. Il
  peut clore une mission sous ses ordres, ou une mission qu'aucun lead en marche ne dirige. Il n'autorise
  jamais une commande. Il ne répond aux questions de ses agents que si vous l'avez permis : son oui vaut alors
  le vôtre, même pour publier.
- **N'importe quel agent** peut en lancer un autre.

Vous pouvez vous passer de lead. Le tableau complet :
[Travailler avec un lead](../guides/work-with-a-lead.md#ce-quun-lead-peut-faire-à-votre-place).

## De la 0.19.0 à la 0.33.0, mettez à jour si vous utilisez la relecture par IA

De la 0.19.0 à la 0.33.0, la session qui relit un travail fini avait un shell limité à des commandes git, et elle
lisait les réglages de la copie qu'elle relisait. Un projet dont la configuration nomme un programme pouvait le faire
lancer par cette session, et la session pouvait lire ou écrire un fichier hors de la copie. Il faut pour cela un
projet, ou un agent qui y travaille, qui pose une telle configuration, et une relecture de ce travail : demandée avec
`r`, ou par la relecture automatique. Aucun usage n'en est connu.

- **Qui doit mettre à jour :** tous ceux qui utilisent la relecture par IA, par sa touche ou par la relecture
  automatique.
- **Comment :** [mettez à jour](../reference/update.md) vers la 0.34.0 ou une version plus récente, relancez le daemon
  (`volee daemon stop && volee daemon start`), puis quittez volee et relancez-le dans chaque fenêtre. `volee --version`
  dit quelle version vous avez.
- **Ce qu'elle répare aussi :** dans la 0.33.0, un changement à haut risque est relu par un deuxième relecteur, et
  ses remarques n'étaient pas lues : la relecture montrait moins de remarques qu'il n'en avait été trouvé.

Seule la dernière version reçoit des correctifs de sécurité.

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
# Seulement si vous le faisiez démarrer avec l'ordinateur :
volee daemon uninstall

volee daemon stop
rm ~/.local/bin/volee
rm -r ~/.config/volee ~/.local/state/volee/daemon
```

L'installeur laisse aussi une ligne dans les fichiers de votre shell et quelques petits fichiers. Et
vous avez peut-être ajouté le fichier qui complète les commandes avec tab :

<details><summary>Enlever ce que l’installeur et la complétion ont laissé</summary>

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
rm -f ~/.zfunc/_volee
```

Avec zsh, vous pouvez aussi enlever de `~/.zshrc` les deux lignes ajoutées pour `~/.zfunc`, si rien d'autre ne
s'en sert.

</details>

**Ce qui reste, parce que c'est à vous :** vos projets, les copies où des agents ont
travaillé et leurs branches, les sessions de vos agents, et les agents encore en marche.
