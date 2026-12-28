---
title: Les commandes
description: Toutes les commandes de volee et toutes leurs options, rangées selon ce que vous voulez faire.
---

Vous pouvez tout faire depuis l'écran de volee. Les commandes servent à un script, à un deuxième terminal, ou aux agents
eux-mêmes.

```sh
volee                    # ouvre l'écran
volee --help             # liste les commandes
volee tell --help        # en explique une, avec ses options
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
| `volee anomalies` | Liste ce que volee trouve anormal de lui-même : un message qui n'est pas arrivé, une question restée sans réponse. Elle ne répare rien |
| `volee events` | Liste ce que vos agents ont dit à volee, du plus ancien au plus récent |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--json` | les quatre | Affiche du JSON, pour un programme |
| `--all` | `volee agents` | Ajoute les sessions terminées |
| `--session <id>` | `volee events` | Seulement cette session |
| `--limit <n>` | `volee events` | Seulement les derniers |

## Lancer un agent

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee launch worker <repository> <name> "<task>"` | Un agent, pour une tâche |
| `volee launch mission <name> "<objective>" --repo <repository>` | Un coordinateur, pour un objectif et plusieurs agents |
| `volee launch lead <name> ["<first task>"]` | Un [lead](../guides/work-with-a-lead.md) |

`<repository>` est un nom que donne `volee repos ls`, ou un dossier. Par exemple :

```sh
volee launch worker shop-api cart-total "Ne compte plus les lignes remboursées dans le total, avec un test"
```

L'agent s'ouvre dans un nouvel onglet de votre multiplexeur si vous en utilisez un, et en arrière-plan sinon. volee refuse
un nom déjà pris, et en propose un libre.

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--repo <repository>` | `mission`, `lead` | Un projet où il travaille. Pour une mission, répétez-la. Pour un lead, le dossier où il démarre |
| `--mission <name>` | `worker` | Ajoute l'agent à une mission ouverte |
| `--model <model>` | les trois | Son modèle |
| `--effort <effort>` | les trois | Son niveau d'effort : `low`, `medium`, `high`, `xhigh` ou `max` |
| `--worker-model <model>` | `mission`, `lead` | Le modèle des agents qu'il lance |
| `--worker-effort <effort>` | `mission`, `lead` | Leur niveau d'effort |
| `--permission-mode <mode>` | les trois | `manual`, `acceptEdits`, `auto` ou `plan`. Refusée à un agent |
| `--lead-answers <yes or no>` | `worker`, `mission` | Si son lead [répond à ses questions pour vous](../guides/work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous). Refusée à un agent |

### Le modèle que volee choisit

Quand vous ne nommez pas de modèle, volee en choisit un d'après les mots de la tâche, en anglais ou en français, et dit
pourquoi :

| La tâche demande de | Modèle | Effort |
| --- | --- | --- |
| Écrire du code, ou volee n'est pas sûr | best | `medium`, ou `high` si elle dit que c'est difficile ou risqué |
| Regarder quelque chose | best | `medium` |
| Relire avant une publication | best | `high` |
| Analyser en profondeur, dit ainsi | best | `max` |
| Préparer, ranger, faire quelque chose de mécanique | light | `low` |

*Best* (le meilleur) et *light* (le léger) sont `opus` et `haiku`, sauf si [vous en décidez autrement](settings.md#claude).

## Suivre une mission

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee mission ls` | Liste les missions ouvertes |
| `volee mission show <name>` | Montre ses actions, c'est-à-dire ce qu'elle a à faire, avec leurs résultats |
| `volee mission ask <name> "<what>"` | Ajoute une action |
| `volee mission start <name> <number>` | Lance une action qui attend |
| `volee mission drop <name> <number>` | En retire une |
| `volee mission move <name> <number>` | En met une à la fin, ou avant une autre |
| `volee mission rename <name> <new name>` | Change le nom affiché. Sa branche garde le premier |
| `volee mission version <name> <x.y.z>` | Change la version qu'elle prépare, ou lui en fait préparer une |
| `volee mission close <name>` | [La clôt](../guides/tidy-up.md#clore-une-mission) |
| `volee fix <repository> "<what is wrong>"` | Ajoute une correction à la [prochaine version](../guides/run-a-mission.md#préparer-une-version) d'un projet |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--all` | `ls` | Ajoute celles qui sont closes |
| `--json` | `ls`, `show`, `close` | Affiche du JSON |
| `--model <model>`, `--effort <effort>` | `ask`, `start`, `volee fix` | Un autre modèle ou un autre niveau d'effort. Si l'agent déjà là tourne avec un autre, un nouvel agent fait l'action |
| `--now` | `ask`, `start` | N'attend pas l'agent au travail : un nouveau démarre à côté |
| `--untested` | `start` | Publie une version dont volee n'a pas vu les tests réussir |
| `--before <number>` | `move` | L'action devant laquelle elle passe |
| `--summary <line>` | `close` | La ligne gardée avec elle |
| `--dry-run` | `close` | Dit ce qui serait arrêté, supprimé et gardé. Ne change rien |
| `--remove <copy>` | `close` | Supprime cette copie même avec des fichiers que git ignore, qui sont perdus. Répétez-la pour une autre |
| `--undone <numbers>` | `close` | Clôt sans ces actions, demandées et pas faites : `--undone 2,3` |
| `--frozen` | `close` | Clôt même si Claude Code dit son coordinateur au travail, quand volee a vu qu'il a fini son tour |

C'est vous, ou le lead qui dirige la mission, qui pouvez la clore, la renommer ou publier sa version. Son coordinateur
ne le peut pas.

## Répondre et écrire

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee answer <agent> "<answer>"` | Répond à sa question : avec des mots, ou le numéro d'un choix. Une réponse par question, dans l'ordre |
| `volee tell <agent> "<message>"` | Lui écrit. `mission:<name>` écrit au coordinateur d'une mission. `-` lit le message sur l'entrée standard |
| `volee tell --list` | Liste les derniers messages, et où en est chacun |
| `volee tell --take-back <number>` | Reprend un message qui n'est pas parti |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--question <id>` | `volee answer` | Quelle question, quand l'agent en pose plusieurs |
| `--wait <seconds>` | `volee tell` | Combien de temps attendre la preuve qu'il est arrivé : 20 secondes si vous ne dites rien |
| `--json` | `volee tell --list` | Affiche du JSON |

Aucune commande ne répond à une demande d'autorisation. Un agent ne peut écrire qu'à ceux sous ses ordres, et ne peut pas
répondre à votre place, sauf un lead à qui vous [l'avez permis](../guides/work-with-a-lead.md#le-laisser-répondre-aux-questions-pour-vous).

## Changer un agent

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee tune <agent>` | Montre ses réglages, ou [les change](../guides/give-work.md#changer-son-modèle-ou-ce-quil-peut-faire) |
| `volee resume [<agent>]` | Liste les agents coupés, ou en reprend un |
| `volee link <session> worker` | La met sous un lead ou dans une mission |
| `volee link <session> mission <name>` | En fait le coordinateur d'une mission |
| `volee link <session> lead` | En fait un lead |
| `volee link <session> alone` | Lui retire son rôle |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--model <model>` | `tune` | Son modèle |
| `--effort <effort>` | `tune` | Son niveau d'effort |
| `--permission-mode <mode>` | `tune` | Son mode d'autorisation. Réservée à vous |
| `--lead-answers <who>` | `tune` | `yes`, `no`, ou `general` pour suivre le réglage commun. Réservée à vous |
| `--yes` | `tune`, `resume --all` | Ne demande pas : accepte de mettre fin à ce qui tourne avec l'agent, ou de tous les reprendre |
| `--cancel` | `tune` | Abandonne un changement qui attend |
| `--all` | `resume` | Reprend tous ceux dont volee est sûr que vous ne les avez pas arrêtés |
| `--json` | `tune`, `resume` | Affiche du JSON |
| `--lead <lead>` | `link … worker`, `link … mission` | Le lead pour qui elle travaille |
| `--mission <name>` | `link … worker` | La mission pour laquelle elle travaille |
| `--objective <text>` | `link … mission` | À quoi sert la mission |

## Prendre un travail fini, et ranger

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee merge <agent>` | [Fusionne son travail](../guides/read-and-merge.md#fusionner) |
| `volee tidy <copy>` | Supprime une copie dont le travail est fusionné. Sa branche reste |
| `volee set-aside <agent or copy>…` | [Met un travail de côté](../guides/tidy-up.md#mettre-un-travail-de-côté) dont personne ne veut maintenant. Sa branche reste |
| `volee release <worker>` | Met fin à un worker qui a tout livré et supprime sa copie |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--dry-run` | les quatre | Vérifie tout, dit ce qui se passerait, ne change rien |
| `--taken-by <who>` | `volee release` | Un autre agent ou une autre branche a repris son travail : sa copie et sa branche restent |

Ces commandes sont à vous. Un agent est refusé, sauf un lead pour le travail sous ses ordres, et un coordinateur pour
`volee release`.

## Mettre volee en place

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee demo` | Le vrai écran, avec des agents inventés. N'écrit rien, ne coûte rien |
| `volee setup` | Trouve vos projets avec l'aide d'une IA, ou sans. N'écrit que ce que vous acceptez |
| `volee doctor` | Dit ce qui manque et ce qui le répare. N'écrit rien |
| `volee agents setup` | Ajoute les lignes de volee aux [réglages de votre agent](agents.md#ce-que-volee-écrit-dans-ses-réglages) |
| `volee agents status` | Dit si elles sont là |
| `volee agents remove` | Les retire, et rien d'autre |
| `volee repos ls` | Liste les projets que volee connaît |
| `volee repos add <path>` | En ajoute un |
| `volee repos rm <name>` | En oublie un. Le projet lui-même n'est pas touché |
| `volee completions <shell>` | Affiche ce qui complète les commandes avec tab : `bash`, `elvish`, `fish`, `powershell` ou `zsh` |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--detect` | `volee setup` | Affiche seulement ce qu'il trouve |
| `--json` | `volee setup --detect`, `volee agents status` | Affiche du JSON |
| `--model <model>` | `volee setup` | Le modèle de l'IA qui aide : `sonnet` si vous ne dites rien |
| `--agent <agent>` | `volee agents setup`, `status`, `remove` | Seulement cet agent, comme `claude` |
| `--project [<folder>]` | les trois mêmes | Un seul projet, au lieu de tout votre compte |
| `--dry-run` | les trois mêmes | Dit ce qui serait fait, n'écrit rien |
| `--project <folder>` | `volee doctor` | Le projet dont le lien avec l'agent est vérifié |
| `--user` | `volee doctor` | Seulement le lien de votre compte |
| `--remove` | `volee doctor` | Retire les lignes de volee du projet, ou de votre compte avec `--user` |

## Choisir vos réglages

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee config ls` | Liste les réglages, leur valeur, et d'où vient chacun |
| `volee config set <name> <value>` | En change un |
| `volee config reset <name>` | Revient à sa valeur de départ |
| `volee config init` | Écrit un exemple de `config.lua`, s'il n'y en a pas |
| `volee config check` | Dit si `config.lua` est juste |
| `volee config path` | Dit où il est |
| `volee theme ls` | Liste les [thèmes](themes.md) |
| `volee theme set <name>` | En choisit un |
| `volee sound status` | Dit ce qui sonne, et avec quel programme |
| `volee sound ls` | Liste les sons de votre système |
| `volee sound test [<kind>]` | En joue un : `question`, `permission`, `opinion` ou `finished` |
| `volee sound set <name> <value>` | En change un, comme `volume 40` ou `permission.enabled on` |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--repo <folder>` | `volee config init` | Écrit un fichier où ce projet est listé. Répétez-la pour un autre |
| `--no-auto-review` | `volee config init` | Écrit un fichier qui désactive la relecture automatique |

Les noms sont dans [Les réglages](settings.md). Un agent est refusé.

## Préparer les copies

Ce que volee lance dans une nouvelle copie d'un projet, avant que l'agent démarre : le plus souvent, l'installation des
paquets. [Où le choisir](../guides/give-work.md#savoir-où-il-travaille)

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee prepare show [<project>]` | Montre ce qui serait lancé. Ne lance rien |
| `volee prepare agree [<project>]` | Le montre, avec la commande à lancer pour l'accepter |
| `volee prepare never [<project>]` | Ne prépare jamais ce projet |
| `volee prepare retry <agent>` | Réessaie, pour un agent qui n'a pas démarré |
| `volee prepare skip <agent>` | Le lance sans préparation |
| `volee prepare stop <agent>` | Arrête une préparation. L'agent ne démarre pas |
| `volee prepare give-up <agent>` | Renonce à un agent qui n'a pas démarré |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--agent <agent>` | `show`, `agree` | Pour un agent qui attend : ce qui a changé depuis votre accord |
| `--run <command>` | `agree` | Lance ceci à la place de ce que volee a trouvé. Répétez-la, dans l'ordre |
| `--copy <file>` | `agree` | Copie ce fichier, que git ignore. Répétez-la pour un autre |
| `--shown <code>` | `agree` | Accepte ce que vous venez de lire. Le code est donné avec |

`volee prepare agree` et `volee prepare never` sont refusées à un agent.

## Faire tourner la partie en arrière-plan

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee daemon status` | Dit s'il tourne et ce qu'il a trouvé |
| `volee daemon start` | Le lance, s'il ne tourne pas |
| `volee daemon stop` | L'arrête. Vos agents continuent, et demandent dans leur propre terminal |
| `volee daemon run` | Le fait tourner dans ce terminal, avec ses journaux |
| `volee daemon install` | Le fait démarrer avec votre session, par launchd sur macOS et systemd sur Linux |
| `volee daemon uninstall` | Arrête de le faire |

`--print`, avec `volee daemon install`, montre seulement le fichier et où il irait.

## Les commandes que tapent vos agents

volee les explique à un agent quand il le lance. Vous n'en avez pas besoin.

| Commande | Ce qu'elle fait |
| --- | --- |
| `volee done "<result>"` | Son action est faite, et ce que cela a donné |
| `volee waits "<why>"` | Il ne peut pas continuer sans vous, et n'a pas d'autre façon de le demander |
| `volee feedback "<text>"` | Vous montre quelque chose, demande ce que vous en pensez, et continue |
| `volee deliver` | Amène le travail d'un worker dans la branche de sa mission |
| `volee propose <command>` | Tape une commande dans un panneau à côté de lui et ne la lance pas : vous appuyez sur Entrée |
| `volee mcp --join <name>` | Donne les [outils MCP](mcp.md) à une autre IA |

| Option | Pour | Ce qu'elle fait |
| --- | --- | --- |
| `--next <goal>` | `volee done` | Une action qu'il propose. Il répète l'option pour une autre. Aucune ne démarre toute seule : c'est vous qui choisissez, ou l'agent qui le dirige |
| `--action <mission>/<number>` | `volee done` | Quelle action, quand il en avait plusieurs |
| `--over` | `volee waits`, `volee feedback` | Il n'attend plus, ou reprend ce qu'il a demandé |
| `--look <address or file>` | `volee feedback` | Ce que vous êtes invité à regarder |
| `--answer <answer>` | `volee feedback` | Une réponse au choix : il en faut deux à six |
| `--about <subject>` | `volee feedback` | Un nom pour le sujet. Une nouvelle demande sur le même sujet remplace la précédente |
| `--harness <kind>` | `volee mcp` | Le programme dans lequel tourne l'IA, comme `codex` |
| `--project <path>` | `volee propose` | Pendant la mise en place seulement : un projet à proposer |
| `--ignore <path>`, `--because <why>` | `volee propose` | Pendant la mise en place seulement : un projet à laisser de côté, et pourquoi |

## Ce que répond une commande

Une commande refusée dit pourquoi, ne change rien, et se termine avec un code différent de zéro. `volee anomalies` se
termine toujours avec zéro, quoi qu'elle trouve.
