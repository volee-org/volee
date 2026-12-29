---
title: Les commandes
description: Toutes les commandes de volee et toutes leurs options, rangées selon ce que vous voulez faire.
---

Vous pouvez tout faire depuis l'écran de volee. Les commandes servent à un script, à un deuxième terminal, ou aux agents
eux-mêmes.

```sh
volee               # ouvre l'écran
volee --help        # liste les commandes
volee tell --help   # en explique une
volee --version
```

Dans les tableaux, `<name>` est un mot que vous donnez, et ce qui est entre `[…]` peut être omis. Un agent se désigne par
son nom, ou par les premiers caractères de l'identifiant de sa session. Une commande qui a besoin du daemon, la partie de
volee qui tourne en arrière-plan, le lance s'il n'est pas là.

## Regarder vos agents

`volee ls` répond à « qui a besoin de moi ? ». `volee agents` répond à « où est le code ? ».

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee ls` | Liste vos agents, ceux qui ont besoin de vous en premier |
| `volee agents` | Liste les sessions avec leur branche, son écart avec sa base, et ce qui est fini |
| `volee anomalies` | Liste les anomalies que volee détecte seul : un message qui n'est pas arrivé, une question restée sans réponse. Cette commande ne répare rien |
| `volee events` | Liste ce que vos agents ont dit à volee, du plus ancien au plus récent |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--json` | les quatre | Affiche du JSON, pour un programme |
| `--all` | `volee agents` | Ajoute les sessions terminées |
| `--session <id>` | `volee events` | Seulement cette session |
| `--limit <n>` | `volee events` | Seulement les derniers événements |

## Lancer un agent

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee launch worker <repository> <name> "<task>"` | Lance un agent, pour une tâche |
| `volee launch mission <name> "<objective>" --repo <repository>` | Lance un coordinateur, pour un objectif et plusieurs agents |
| `volee launch lead <name> ["<first task>"]` | Lance un [lead](../guides/work-with-a-lead.md) |

`<repository>` est un nom que donne `volee repos ls`, ou un dossier. Par exemple :

```sh
volee launch worker shop-api cart-total \
  "Ne compte plus les lignes remboursées"
```

Depuis un [multiplexeur](multiplexers.md), l'agent s'ouvre dans un nouvel onglet. Depuis un terminal ordinaire, il tourne
en arrière-plan, et volee peut l'ouvrir. volee refuse un nom déjà pris et en propose un libre.

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--repo <repository>` | `mission`, `lead` | Le projet où travaille la mission : répétez l'option pour en donner plusieurs. Pour un lead, le dossier où il démarre |
| `--mission <name>` | `worker` | Ajoute l'agent à une mission ouverte |
| `--model <model>` | les trois | Le modèle de l'agent |
| `--effort <effort>` | les trois | Le niveau d'effort de l'agent : `low`, `medium`, `high`, `xhigh` ou `max` |
| `--worker-model <model>` | `mission`, `lead` | Le modèle des agents qu'il lance |
| `--worker-effort <effort>` | `mission`, `lead` | Le niveau d'effort des agents qu'il lance |
| `--permission-mode <mode>` | les trois | Le mode d'autorisation : `manual`, `acceptEdits`, `auto` ou `plan`. Un agent ne peut pas utiliser cette option |
| `--lead-answers <yes or no>` | `worker`, `mission` | `yes` : son lead [répond à ses questions pour vous](../guides/work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous). Un agent ne peut pas utiliser cette option |

### Le modèle que volee choisit

Quand vous ne nommez pas de modèle, volee en choisit un d'après les mots de la tâche, en anglais ou en français, et dit
pourquoi :

| La tâche demande de | Modèle | Effort |
| --- | --- | --- |
| Écrire du code, ou volee n'est pas sûr | best | `medium`, ou `high` si la tâche se dit difficile ou risquée |
| Regarder quelque chose | best | `medium` |
| Relire avant une publication | best | `high` |
| Analyser en profondeur, si la tâche emploie ces mots | best | `max` |
| Préparer, ranger, faire quelque chose de mécanique | light | `low` |

*Best* (le meilleur) et *light* (le léger) sont `opus` et `haiku`, sauf si [vous en décidez autrement](settings.md#claude).

## Suivre une mission

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee mission ls` | Liste les missions ouvertes |
| `volee mission show <name>` | Montre les actions de la mission, c'est-à-dire ce qu'elle a à faire, avec leurs résultats |
| `volee mission ask <name> "<what>"` | Ajoute une action à la mission |
| `volee mission start <name> <number>` | Lance une action qui attend |
| `volee mission drop <name> <number>` | Retire une action |
| `volee mission move <name> <number>` | Déplace une action à la fin, ou avant une autre |
| `volee mission rename <name> <new name>` | Change le nom affiché de la mission. Sa branche garde l'ancien nom |
| `volee mission version <name> <x.y.z>` | Change le numéro de la version que la mission prépare, ou lui demande d'en préparer une |
| `volee mission close <name>` | Clôt (ferme) la mission et [range ce qu'elle laisse](../guides/tidy-up.md#clore-une-mission) |
| `volee fix <repository> "<what is wrong>"` | Ajoute une correction à la [prochaine version](../guides/run-a-mission.md#préparer-une-version) d'un projet |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--all` | `ls` | Ajoute les missions closes |
| `--json` | `ls`, `show`, `close` | Affiche du JSON |
| `--model <model>`, `--effort <effort>` | `ask`, `start`, `volee fix` | Le modèle ou le niveau d'effort de l'action. Si l'agent en place en utilise un autre, un nouvel agent se charge de l'action |
| `--now` | `ask`, `start` | N'attend pas la fin du travail en cours : un nouvel agent démarre à côté |
| `--untested` | `start` | Publie une version dont volee n'a pas vu les tests réussir |
| `--before <number>` | `move` | L'action devant laquelle placer celle-ci |
| `--summary <line>` | `close` | La ligne conservée avec la mission |
| `--dry-run` | `close` | Dit ce qui serait arrêté, supprimé et gardé. Ne change rien |
| `--remove <copy>` | `close` | Supprime cette copie, même si elle contient des fichiers que git ignore : ils sont perdus. Répétez l'option pour une autre copie |
| `--undone <numbers>` | `close` | Clôt la mission sans ces actions, demandées mais pas faites : `--undone 2,3` |
| `--frozen` | `close` | Clôt la mission même si Claude Code indique que le coordinateur travaille encore, à condition que volee ait vu son tour se terminer |

C'est vous, ou le lead qui dirige la mission, qui pouvez la clore, la renommer ou publier sa version. Son coordinateur
ne le peut pas.

## Répondre et écrire

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee answer <agent> "<answer>"` | Répond à la question de l'agent : avec des mots, ou avec le numéro d'un choix. S'il pose plusieurs questions, donnez une réponse pour chacune, dans l'ordre |
| `volee tell <agent> "<message>"` | Écrit à l'agent. `mission:<name>` écrit au coordinateur d'une mission. `-` lit le message sur l'entrée standard |
| `volee tell --list` | Liste les derniers messages et dit où en est chacun |
| `volee tell --take-back <number>` | Annule un message qui n'est pas encore parti |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--question <id>` | `volee answer` | La question à laquelle vous répondez, quand l'agent en pose plusieurs |
| `--wait <seconds>` | `volee tell` | Le temps pendant lequel volee attend la preuve que le message est arrivé : 20 secondes si vous ne dites rien |
| `--json` | `volee tell --list` | Affiche du JSON |

Aucune commande ne répond à une demande d'autorisation. Un agent ne peut écrire qu'à ceux sous ses ordres. Il ne peut
pas répondre à votre place, sauf si c'est un lead à qui vous [l'avez permis](../guides/work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous).

## Changer un agent

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee tune <agent>` | Montre les réglages de l'agent, ou [les change](../guides/give-work.md#changer-son-modèle-ou-ce-quil-peut-faire) |
| `volee resume [<agent>]` | Liste les agents coupés, ou reprend celui que vous nommez |
| `volee link <session> worker` | Met la session sous un lead ou dans une mission |
| `volee link <session> mission <name>` | Fait de la session le coordinateur d'une mission |
| `volee link <session> lead` | Fait de la session un lead |
| `volee link <session> alone` | Retire son rôle à la session |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--model <model>` | `tune` | Le nouveau modèle de l'agent |
| `--effort <effort>` | `tune` | Le nouveau niveau d'effort de l'agent |
| `--permission-mode <mode>` | `tune` | Le nouveau mode d'autorisation de l'agent. Vous seul pouvez le changer |
| `--lead-answers <who>` | `tune` | `yes` ou `no` : son lead répond, ou non, à ses questions pour vous. `general` : comme pour tous les agents. Vous seul pouvez le changer |
| `--yes` | `tune`, `resume --all` | Ne demande pas de confirmation : les programmes lancés par l'agent sont arrêtés, ou tous les agents sont repris |
| `--cancel` | `tune` | Abandonne un changement qui attend |
| `--all` | `resume` | Reprend tous les agents, sauf ceux que vous avez peut-être arrêtés vous-même |
| `--json` | `tune`, `resume` | Affiche du JSON |
| `--lead <lead>` | `link … worker`, `link … mission` | Le lead pour lequel la session travaille |
| `--mission <name>` | `link … worker` | La mission pour laquelle la session travaille |
| `--objective <text>` | `link … mission` | L'objectif de la mission |

## Prendre un travail fini, et ranger

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee merge <agent>` | [Fusionne le travail de l'agent](../guides/read-and-merge.md#fusionner) |
| `volee tidy <copy>` | Supprime une copie dont le travail est fusionné. La branche reste |
| `volee set-aside <agent or copy>…` | [Met de côté un travail](../guides/tidy-up.md#mettre-un-travail-de-côté) dont personne ne veut maintenant. La branche reste |
| `volee release <worker>` | Met fin à un worker qui a tout livré et supprime sa copie |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--dry-run` | les quatre | Vérifie tout et dit ce qui se passerait, sans rien changer |
| `--taken-by <who>` | `volee release` | L'agent ou la branche qui a repris le travail de ce worker. La copie et la branche du worker restent. Un lead ne peut pas le dire, seulement le coordinateur ou vous |

Ces commandes sont à vous. Un agent ne peut pas les lancer, sauf un lead, pour le travail sous ses ordres, et un
coordinateur, pour `volee release`.

## Mettre volee en place

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee demo` | Ouvre le vrai écran, avec des agents inventés. N'écrit rien, ne coûte rien |
| `volee setup` | [Trouve vos projets](../start/first-start.md), avec l'aide d'une IA ou sans. N'écrit que ce que vous acceptez |
| `volee doctor` | Dit ce qui manque et comment le réparer. N'écrit rien, sauf avec `--remove` |
| `volee agents setup` | Ajoute les lignes de volee aux [réglages de votre agent](agents.md#ce-que-volee-écrit-dans-ses-réglages) |
| `volee agents status` | Dit si les lignes de volee sont là |
| `volee agents remove` | Retire les lignes de volee, sans toucher au reste |
| `volee repos ls` | Liste les projets que volee connaît |
| `volee repos add <path>` | Ajoute un projet |
| `volee repos rm <name>` | Oublie un projet. Ses fichiers ne sont pas touchés |
| `volee completions <shell>` | Affiche ce qui complète les commandes avec tab : `bash`, `elvish`, `fish`, `powershell` ou `zsh` |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--detect` | `volee setup` | Affiche seulement ce que volee trouve |
| `--json` | `volee setup --detect`, `volee agents status` | Affiche du JSON |
| `--model <model>` | `volee setup` | Le modèle de l'IA qui aide : `sonnet` si vous ne dites rien |
| `--agent <agent>` | `volee agents setup`, `status`, `remove` | Seulement cet agent, comme `claude` |
| `--project [<folder>]` | les trois mêmes | Agit sur un seul projet, au lieu de tout votre compte |
| `--dry-run` | les trois mêmes | Dit ce qui serait fait, sans rien écrire |
| `--project <folder>` | `volee doctor` | Le projet dont le lien avec l'agent est vérifié |
| `--user` | `volee doctor` | Vérifie seulement le lien de votre compte avec l'agent |
| `--remove` | `volee doctor` | Retire les lignes de volee du projet, ou de votre compte avec `--user` |

## Choisir vos réglages

<!-- re-read with the next release: `volee config ls` will print a second line, "chosen in volee; config.lua says on,
line 12". `volee config check` will say "what is chosen in volee over a line of this file wins". The window of the
themes will say "config.lua sets theme = "nord": the one you keep here wins over it." `volee theme ls` will say "…:
`theme set` wins over it.", or "chosen in volee; config.lua says "nord": `volee config reset theme` goes back to it."
`theme set` will no longer refuse a key of config.lua. The line "config.lua sets sound.volume, which wins: change it
there" goes away: the setting changes, and `sound set` no longer refuses a key of config.lua. `volee sound status`
will say "(config.lua holds the rest, key by key)". -->

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee config ls` | Liste les réglages, avec leur valeur et l'endroit d'où elle vient |
| `volee config set <name> <value>` | Change un réglage |
| `volee config reset <name>` | Remet un réglage à sa valeur de départ |
| `volee config init` | Écrit un exemple de `config.lua`, s'il n'y en a pas |
| `volee config check` | Dit si `config.lua` est juste |
| `volee config path` | Dit où est `config.lua` |
| `volee theme ls` | Liste les [thèmes](themes.md) |
| `volee theme set <name>` | Choisit un thème |
| `volee sound status` | Dit ce qui sonne, et avec quel programme |
| `volee sound ls` | Liste les sons de votre système |
| `volee sound test [<kind>]` | Joue le son de `question`, `permission`, `opinion` ou `finished` |
| `volee sound set <name> <value>` | Change un réglage du son, comme `volume 40` ou `permission.enabled on` |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--repo <folder>` | `volee config init` | Écrit un fichier où ce projet est listé. Répétez l'option pour un autre projet |
| `--no-auto-review` | `volee config init` | Écrit un fichier qui désactive la relecture automatique. Sans fichier : `volee config set review.auto off` |

Les noms des réglages sont dans [Les réglages](settings.md). Un agent ne peut pas les changer.

## Préparer les copies

Ce que volee lance dans une nouvelle copie d'un projet, avant que l'agent démarre : le plus souvent, l'installation des
paquets. [Où le choisir](../guides/give-work.md#savoir-où-il-travaille)

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee prepare show [<project>]` | Montre les commandes qui seraient lancées, sans les lancer |
| `volee prepare agree [<project>]` | Montre les commandes, et ce qu'il faut taper pour les accepter |
| `volee prepare never [<project>]` | Ne prépare jamais ce projet |
| `volee prepare retry <agent>` | Relance la préparation d'un agent qui n'a pas démarré |
| `volee prepare skip <agent>` | Lance l'agent sans préparation |
| `volee prepare stop <agent>` | Arrête une préparation. L'agent ne démarre pas |
| `volee prepare give-up <agent>` | Renonce à un agent qui n'a pas démarré |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--agent <agent>` | `show`, `agree` | Pour un agent qui attend : montre ce qui a changé depuis votre accord |
| `--run <command>` | `agree` | Lance cette commande à la place de celles que volee a trouvées. Répétez l'option pour en donner plusieurs, dans l'ordre |
| `--copy <file>` | `agree` | Copie ce fichier, que git ignore. Répétez l'option pour un autre fichier |
| `--shown <code>` | `agree` | Accepte les commandes que vous venez de lire. volee affiche ce code avec elles |

`volee prepare agree` et `volee prepare never` sont refusées à un agent.

## Faire tourner la partie en arrière-plan

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee daemon status` | Dit si le daemon tourne et ce qu'il a trouvé |
| `volee daemon start` | Lance le daemon, s'il ne tourne pas |
| `volee daemon stop` | Arrête le daemon. Vos agents continuent et posent leurs questions dans leur propre terminal |
| `volee daemon run` | Fait tourner le daemon dans ce terminal, avec ses journaux |
| `volee daemon install` | Fait démarrer le daemon avec votre session, par launchd sur macOS et systemd sur Linux |
| `volee daemon uninstall` | Annule ce démarrage automatique |

`--print`, avec `volee daemon install`, montre seulement le fichier et où il irait.

## Les commandes que tapent vos agents

volee les explique à un agent quand il le lance. Vous n'en avez pas besoin.

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee done "<result>"` | Dit que son action est faite, et ce qu'elle a donné |
| `volee waits "<why>"` | Dit que l'agent ne peut pas continuer sans vous, quand il n'a pas d'autre façon de le demander |
| `volee feedback "<text>"` | Vous montre quelque chose et demande votre avis. L'agent continue sans attendre |
| `volee deliver` | Amène le travail d'un worker dans la branche de sa mission |
| `volee propose <command>` | Tape une commande dans [un panneau ou une fenêtre près de l'agent](multiplexers.md#ce-que-chacun-permet), sans la lancer : c'est vous qui appuyez sur `entrée` |
| `volee mcp --join <name>` | Donne les [outils MCP](mcp.md) à une autre IA |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--next <goal>` | `volee done` | Une action que l'agent propose : vous la choisissez, ou l'agent qui le dirige. Il répète l'option pour une autre |
| `--action <mission>/<number>` | `volee done` | L'action qui est faite, quand l'agent en avait plusieurs |
| `--over` | `volee waits`, `volee feedback` | L'agent n'attend plus, ou retire sa demande |
| `--look <address or file>` | `volee feedback` | L'adresse ou le fichier que l'agent vous invite à regarder |
| `--answer <answer>` | `volee feedback` | Une des réponses au choix : il en faut entre deux et six |
| `--about <subject>` | `volee feedback` | Un nom pour le sujet. Une nouvelle demande sur le même sujet remplace la précédente |
| `--harness <kind>` | `volee mcp` | Le programme dans lequel tourne l'IA, comme `codex` |
| `--project <path>` | `volee propose` | Pendant la mise en place seulement : un projet à proposer |
| `--ignore <path>`, `--because <why>` | `volee propose` | Pendant la mise en place seulement : un projet à laisser de côté, et pourquoi |

## Ce que répond une commande

Une commande refusée dit pourquoi, ne change rien, et se termine avec un code différent de zéro. `volee anomalies` se
termine toujours avec zéro, quoi qu'elle trouve.
